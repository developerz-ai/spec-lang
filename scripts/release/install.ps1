# Installs one release of spec-lang on Windows: checks the sum of its file, puts one program in place and its folder on your PATH.
#
#   irm https://github.com/developerz-ai/spec-lang/releases/latest/download/install.ps1 | iex
#
#   SPEC_LANG_VERSION  the release, `1.0.0`; the latest one when it is not set
#   SPEC_LANG_DIR      where the program goes; %LOCALAPPDATA%\Programs\spec-lang when it is not set
#   SPEC_LANG_FROM     a URL that has the files of a release, instead of GitHub
#
# Everything is inside a function, so that a download that broke off runs nothing.

function Install-SpecLang {
  $ErrorActionPreference = 'Stop'
  if ($env:OS -ne 'Windows_NT') { throw 'this is for Windows: elsewhere it is install.sh' }
  if (-not [Environment]::Is64BitOperatingSystem) { throw 'there is no release for 32 bits' }

  $releases = 'https://github.com/developerz-ai/spec-lang/releases'
  $from = if ($env:SPEC_LANG_FROM) { $env:SPEC_LANG_FROM }
    elseif ($env:SPEC_LANG_VERSION) { "$releases/download/v$($env:SPEC_LANG_VERSION.TrimStart('v'))" }
    else { "$releases/latest/download" }
  $dir = if ($env:SPEC_LANG_DIR) { $env:SPEC_LANG_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\spec-lang' }
  # Windows on arm64 runs x86-64.
  $file = 'spec-lang-x86_64-pc-windows-msvc.tar.gz'

  $tmp = Join-Path ([IO.Path]::GetTempPath()) "spec-lang-$([Guid]::NewGuid())"
  New-Item -ItemType Directory $tmp | Out-Null
  try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $web = New-Object Net.WebClient
    foreach ($name in 'SHA256SUMS', $file) {
      try { $web.DownloadFile("$from/$name", (Join-Path $tmp $name)) } catch { throw "cannot get $from/$name" }
    }
    $line = Get-Content (Join-Path $tmp 'SHA256SUMS') | Where-Object { $_ -match "^([0-9a-f]{64}) [ *]$([regex]::Escape($file))$" }
    if (-not $line) { throw "$from/SHA256SUMS does not name $file" }
    $want = $line.Substring(0, 64)
    $found = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $file)).Hash.ToLowerInvariant()
    if ($found -ne $want) { throw "$file is not what was released: its sum is $found, and SHA256SUMS says $want" }

    & (Join-Path $env:SystemRoot 'System32\tar.exe') -xzf (Join-Path $tmp $file) -C $tmp spec-lang.exe
    if ($LASTEXITCODE -ne 0) { throw "$file cannot be unpacked" }
    $version = & (Join-Path $tmp 'spec-lang.exe') --version
    if ($LASTEXITCODE -ne 0) { throw "$file does not run on this machine" }
    New-Item -ItemType Directory -Force $dir | Out-Null
    $program = Join-Path $dir 'spec-lang.exe'
    # A program that runs cannot be written over, but it can be moved.
    if (Test-Path $program) { Move-Item -Force $program "$program.old" }
    Move-Item (Join-Path $tmp 'spec-lang.exe') $program
    Remove-Item -ErrorAction SilentlyContinue "$program.old"
    Write-Output "$version is $program"

    # Read and written as it stands: other entries of it may name variables, like %USERPROFILE%.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $path = $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -notcontains $dir) {
      $key.SetValue('Path', (@($dir) + ($path -split ';' | Where-Object { $_ }) -join ';'), 'ExpandString')
      Write-Output "$dir is on your PATH from the next login on"
    }
    $key.Close()
    $env:Path = "$dir;$env:Path"
    Write-Output 'next: spec-lang init hello'
  } finally {
    Remove-Item -Recurse -Force $tmp
  }
}

Install-SpecLang
