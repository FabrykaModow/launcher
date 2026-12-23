param(
  [ValidateSet('dev', 'build', 'test', 'bundle')]
  [string]$Task = 'dev',
  [ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')]
  [string]$Version,
  [string]$KeyPath
)

$ErrorActionPreference = 'Stop'
if ($Task -ne 'bundle' -and ($Version -or $KeyPath)) {
  throw '-Version and -KeyPath require the bundle task.'
}
if ($KeyPath) {
  $KeyPath = (Resolve-Path -LiteralPath $KeyPath).Path
}

Push-Location $PSScriptRoot
try {
  if (Test-Path .tools/cargo/bin/cargo.exe) {
    $env:CARGO_HOME = "$PSScriptRoot\.tools\cargo"
    $env:RUSTUP_HOME = "$PSScriptRoot\.tools\rustup"
    $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
  }
  if (!(Test-Path node_modules)) {
    npm.cmd ci
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
  }
  if ($Version) {
    $current = (Get-Content -Raw package.json | ConvertFrom-Json).version
    if ([version]$Version -lt [version]$current) { throw "Version downgrade from $current to $Version is not supported." }
    if ($Version -ne $current) {
      $utf8 = [Text.UTF8Encoding]::new($false)
      foreach ($path in @('package.json','package-lock.json','src-tauri/tauri.conf.json','src-tauri/Cargo.toml')) {
        $full = (Resolve-Path $path).Path
        $text = [IO.File]::ReadAllText($full)
        $pattern = if ($path -like '*.toml') { '(?m)^version = "' } else { '(?m)^ {2,6}"version": "' }
        $count = if ($path -eq 'package-lock.json') { 2 } else { 1 }
        $regex = [regex]($pattern + [regex]::Escape($current) + '"')
        if ($regex.Matches($text).Count -lt $count) { throw "Version mismatch in $path" }
        $next = $regex.Replace($text, {param($m) $m.Value.Replace($current,$Version)}, $count)
        [IO.File]::WriteAllText($full,$next,$utf8)
      }
    }
  }
  switch ($Task) {
    dev { npm.cmd run desktop }
    build { npm.cmd run release }
    bundle {
      npm.cmd run tauri build -- --bundles nsis
      if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
      & "$PSScriptRoot\package-update.ps1" -KeyPath $KeyPath
      exit 0
    }
    test {
      node --test tests/catalog.test.mjs
      if ($LASTEXITCODE) { exit $LASTEXITCODE }
      cargo test --release --manifest-path src-tauri/Cargo.toml
    }
  }
  exit $LASTEXITCODE
} finally {
  Pop-Location
}