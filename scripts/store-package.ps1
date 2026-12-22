# Packs a built Lorewright folder as an MSIX for the Microsoft Store, which signs it.
#   scripts/store-package.ps1 -App dist/Lorewright -Version 2.1.0 -Out dist/store
#   ... -Test     also signs a copy with a throwaway certificate, installs it and starts it.
#                 Needs an administrator, and is meant for a build machine: it trusts that
#                 certificate and leaves the package installed.
# Needs the Windows SDK (makeappx, makepri, signtool).
param(
  [Parameter(Mandatory)] [string] $App,
  [Parameter(Mandatory)] [string] $Version,
  [string] $Out = "dist/store",
  [switch] $Test
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" |
  Sort-Object { [version] $_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw "the Windows SDK is missing" }
function Sdk([string] $tool) {
  & (Join-Path $sdk.DirectoryName $tool) @args | Out-Host
  if ($LASTEXITCODE) { throw "$tool failed ($LASTEXITCODE)" }
}

# A PC may not have Microsoft's C++ runtime, so neither program may ask for it (.cargo/config.toml).
foreach ($exe in "Lorewright.exe", "lorewright-cli.exe") {
  $bytes = [IO.File]::ReadAllBytes((Resolve-Path (Join-Path $App $exe)))
  if ([Text.Encoding]::ASCII.GetString($bytes) -match "(?i)VCRUNTIME140\.dll") {
    throw "$exe needs VCRUNTIME140.dll, which Windows doesn't come with"
  }
}

# The Store wants a.b.c.0: a pre-release's suffix has no place in it.
$v = ($Version -replace '^v', '' -replace '-.*$', '') + ".0"

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$stage = Join-Path $Out "stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
Copy-Item -Recurse $App $stage
Copy-Item -Recurse (Join-Path $root "packaging/store/images") (Join-Path $stage "images")
[xml] $m = Get-Content (Join-Path $root "packaging/store/AppxManifest.xml")
$m.Package.Identity.Version = $v
$m.Save((Join-Path $stage "AppxManifest.xml"))

# The index that lets Windows pick the icon of the right size.
$pri = Join-Path $Out "priconfig.xml"
Sdk makepri.exe createconfig /cf $pri /dq en-US /o
# Everything in the one index: the default splits larger icons off for a bundle, which this isn't.
[xml] $c = Get-Content $pri
$c.resources.RemoveChild($c.resources.SelectSingleNode("packaging")) | Out-Null
$c.Save($pri)
Sdk makepri.exe new /pr $stage /cf $pri /mn (Join-Path $stage "AppxManifest.xml") /of (Join-Path $stage "resources.pri") /o

$msix = Join-Path $Out "Lorewright-$v-x64.msix"
Sdk makeappx.exe pack /d $stage /p $msix /o
Remove-Item -Recurse -Force $stage
Remove-Item $pri
Write-Host "Packed $msix"
if (-not $Test) { return }

$name = $m.Package.Identity.Name
$publisher = $m.Package.Identity.Publisher
$signed = Join-Path ([IO.Path]::GetTempPath()) "Lorewright-test.msix"
Copy-Item $msix $signed -Force
$cert = New-SelfSignedCertificate -Type Custom -Subject $publisher -KeyUsage DigitalSignature `
  -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddDays(1) `
  -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
$cer = Join-Path ([IO.Path]::GetTempPath()) "Lorewright-test.cer"
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
Sdk signtool.exe sign /fd SHA256 /sha1 $cert.Thumbprint $signed

# Windows PowerShell has the Appx commands; newer PowerShell only borrows them.
powershell -NoProfile -Command "`$ErrorActionPreference='Stop'; Add-AppxPackage '$signed'"
if ($LASTEXITCODE) { throw "the package doesn't install" }
$family = (powershell -NoProfile -Command "(Get-AppxPackage '$name').PackageFamilyName").Trim()
Write-Host "Installed $family"

# The command line tool, by its alias, with its plugins.
$cli = "$env:LOCALAPPDATA\Microsoft\WindowsApps\$family\lorewright-cli.exe"
# Not in the temporary folder, which is in AppData: Windows keeps a package's writes there apart.
$vault = Join-Path $env:USERPROFILE "Documents\lorewright-store-test"
if (Test-Path $vault) { Remove-Item -Recurse -Force $vault }
New-Item -ItemType Directory -Force $vault | Out-Null
foreach ($a in @("--version"), @("plugins", "--check"), @("--root", $vault, "init")) {
  & $cli @a | Out-Host
  if ($LASTEXITCODE) { throw "lorewright-cli $a failed ($LASTEXITCODE)" }
}
if (-not (Get-ChildItem -Force $vault)) { throw "lorewright-cli wrote nothing in the vault" }

# The app: it must open its window and still be there a little later.
Start-Process "shell:AppsFolder\$family!Lorewright"
$log = "$env:LOCALAPPDATA\Packages\$family\LocalCache\Roaming\Lorewright\lorewright.log"
$drawn = $false
foreach ($i in 1..60) {
  Start-Sleep 1
  if ((Test-Path $log) -and (Select-String -Quiet "first drawn" $log)) { $drawn = $true; break }
}
Start-Sleep 5
if (Test-Path $log) { Get-Content $log -Tail 30 | Out-Host }
$running = Get-Process Lorewright -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -like "*WindowsApps*" }
if (-not $running) { throw "the app isn't running" }
$running | Stop-Process
if (-not $drawn) { throw "the app never drew its window" }
Write-Host "The Store package installs, and the app and the command line tool start."
