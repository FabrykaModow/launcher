param([string]$KeyPath)

$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
  $config = Get-Content -Raw -Encoding UTF8 src-tauri/tauri.conf.json | ConvertFrom-Json
  $version = $config.version
  if ($version -notmatch '^\d+\.\d+\.\d+$' -or $version -ne (Get-Content -Raw package.json | ConvertFrom-Json).version) {
    throw 'Invalid or inconsistent package version.'
  }
  $source = 'src-tauri\target\release'
  $setupName = "$($config.productName)_$($version)_x64-setup.exe"
  $setup = "$source\bundle\nsis\$setupName"
  $exe = "$source\fm-launcher.exe"
  if (!(Test-Path -LiteralPath $setup) -or !(Test-Path -LiteralPath $exe)) { throw 'Missing executable or NSIS installer.' }
  if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $version) { throw 'Executable version mismatch' }
  New-Item -ItemType Directory -Force -Path 'release\portable' | Out-Null
  if ($KeyPath) {
    $public = (Get-Content -LiteralPath "$KeyPath.pub" -Raw).Trim()
    if ($public -cne $config.plugins.updater.pubkey) { throw 'Signing key mismatch.' }
    $target = "release\updates\$version"
    New-Item -ItemType Directory -Force -Path $target | Out-Null
    $artifacts = @{ setup = $setup; portable = $exe }
    foreach ($kind in $artifacts.Keys) {
      $out = "$target\FM-Launcher-$version-$kind.exe"
      Copy-Item -LiteralPath $artifacts[$kind] -Destination $out
      & node_modules/.bin/tauri.cmd signer sign -f $KeyPath --app-version $version $out | Out-Null
      if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath "$out.sig")) { throw "Signing failed for $kind" }
    }
  }
  Copy-Item -LiteralPath $setup -Destination release
  Copy-Item -LiteralPath $exe,"$source\WebView2Loader.dll" -Destination release\portable
  Compress-Archive -LiteralPath release\portable\fm-launcher.exe,release\portable\WebView2Loader.dll -DestinationPath "release\FM-Launcher-$version-portable.zip" -Force
} finally {
  Pop-Location
}