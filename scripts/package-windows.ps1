param(
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Label
)

$ErrorActionPreference = 'Stop'

Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $toolsPath = (New-Item -ItemType Directory -Force -Path .tools).FullName
    $stage = (New-Item -ItemType Directory -Path (Join-Path $toolsPath ([guid]::NewGuid()))).FullName
    try {
        $inputPath = (New-Item -ItemType Directory -Path (Join-Path $stage 'input')).FullName
        $outputPath = Join-Path $stage 'output'
        Copy-Item target/release/hatebu-reader.exe (Join-Path $inputPath 'HatebuReader.exe')
        Copy-Item LICENSE, README.md, THIRD-PARTY-LICENSES.html $inputPath
        Copy-Item assets/readability/LICENSE.md (Join-Path $inputPath 'Readability-LICENSE.md')

        $vpkPath = Join-Path $toolsPath 'vpk'
        dotnet tool install vpk --version 1.2.161 --tool-path $vpkPath
        if ($LASTEXITCODE -ne 0) { throw 'vpk 1.2.161 をインストールできませんでした' }
        & (Join-Path $vpkPath 'vpk.exe') pack --runtime win-x64 --channel win --delta None --noInst `
            --packId diffshare.HatebuReader --packTitle HatebuReader --packVersion $Version `
            --packDir $inputPath --outputDir $outputPath --mainExe HatebuReader.exe --icon assets/icon/icon.ico
        if ($LASTEXITCODE -ne 0) { throw 'vpk で配布物を作れませんでした' }

        $dist = (New-Item -ItemType Directory -Force -Path dist).FullName
        $zip = Join-Path $dist "HatebuReader-$Label-windows-x64.zip"
        $portable = Join-Path $outputPath 'diffshare.HatebuReader-win-Portable.zip'
        $archive = [System.IO.Compression.ZipFile]::OpenRead($portable)
        try {
            foreach ($name in '.portable', 'HatebuReader.exe', 'Update.exe', 'current/HatebuReader.exe') {
                if ($null -eq $archive.GetEntry($name)) { throw "配布用 ZIP に $name がありません" }
            }
        } finally {
            $archive.Dispose()
        }
        $manifest = Join-Path $outputPath 'releases.win.json'
        $packageName = "diffshare.HatebuReader-$Version-full.nupkg"
        $package = Get-Item -LiteralPath (Join-Path $outputPath $packageName)
        $assets = @((Get-Content -Raw -LiteralPath $manifest | ConvertFrom-Json).Assets)
        $asset = $assets[0]
        if ($assets.Count -ne 1 -or $asset.PackageId -cne 'diffshare.HatebuReader' -or
            $asset.Version -cne $Version -or $asset.Type -cne 'Full' -or $asset.FileName -cne $packageName -or
            $asset.Size -ne $package.Length -or $asset.SHA256 -ne (Get-FileHash -LiteralPath $package.FullName).Hash) {
            throw 'releases.win.json が全量パッケージと一致しません'
        }
        Copy-Item -LiteralPath $portable -Destination $zip -Force
        Copy-Item -LiteralPath $package.FullName, $manifest -Destination $dist -Force
    } finally {
        $resolvedStage = (Resolve-Path -LiteralPath $stage).ProviderPath
        if ((Split-Path -Parent $resolvedStage) -eq $toolsPath) {
            Remove-Item -LiteralPath $resolvedStage -Recurse -Force
        }
    }
} finally {
    Pop-Location
}
