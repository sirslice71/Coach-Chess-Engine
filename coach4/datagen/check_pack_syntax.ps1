# Parse only: never invoke the scripts being checked.
param([string]$Root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..')))
$ErrorActionPreference='Stop'
$files=@()
foreach($relative in @('coach4/pack','dashboard','coach4/dashboard')){
 $dir=Join-Path $Root $relative
 if(Test-Path -LiteralPath $dir -PathType Container){
  $files+=Get-ChildItem -LiteralPath $dir -Filter '*.ps1' -File -Recurse
 }
}
$files=@($files|Sort-Object FullName -Unique)
if(-not $files.Count){throw "No PowerShell pack/dashboard scripts found under $Root"}
$failures=New-Object 'System.Collections.Generic.List[string]'
foreach($file in $files){
 $tokens=$null;$errors=$null
 $null=[Management.Automation.Language.Parser]::ParseFile($file.FullName,[ref]$tokens,[ref]$errors)
 foreach($errorItem in $errors){$failures.Add(('{0}:{1}:{2}: {3}' -f $file.FullName,$errorItem.Extent.StartLineNumber,$errorItem.Extent.StartColumnNumber,$errorItem.Message))}
}
if($failures.Count){throw ("PowerShell parse failures ("+$failures.Count+"):"+[Environment]::NewLine+($failures -join [Environment]::NewLine))}
Write-Host "PASS: parsed all $($files.Count) pack/dashboard scripts under $Root; no script executed."
