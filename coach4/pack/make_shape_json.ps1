param(
 [Parameter(Mandatory=$true)][string]$Checkpoint,
 [Parameter(Mandatory=$true)][int]$Width,
 [Parameter(Mandatory=$true)][int]$QB,
 [Parameter(Mandatory=$true)][double]$Clip,
 [string]$DataFiles='',
 [string]$TrainerCommit='',
 [string]$Trainer=''
)
$ErrorActionPreference='Stop'
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$Checkpoint=(Resolve-Path -LiteralPath $Checkpoint).Path
if(Test-Path -LiteralPath (Join-Path $Checkpoint 'shape.json')){throw 'shape.json already exists; refusing to overwrite'}
if($Width -lt 16 -or $Width -gt 4096 -or $Width%16 -ne 0){throw 'Width must be a multiple of 16 from 16 to 4096'}
if($QB -lt 16 -or $QB -gt 1024 -or 255*$QB -gt 32767 -or [double]::IsNaN($Clip) -or $Clip -le 0 -or $Clip -gt 1.98 -or 255*$QB*$Clip -gt 32767){throw 'Invalid QB/Clip'}
$expected=[long]([math]::Ceiling(((771*[long]$Width+1)*2+10)/64.0)*64)
$quant=Get-Item -LiteralPath (Join-Path $Checkpoint 'quantised.bin')
if($quant.Length -ne $expected){throw "quantised.bin size: expected $expected; got $($quant.Length)"}
foreach($file in @('raw.bin','optimiser_state/weights.bin')){
 if(-not(Test-Path -LiteralPath (Join-Path $Checkpoint $file) -PathType Leaf)){throw "Missing checkpoint file: $file"}
}
$inv=[Globalization.CultureInfo]::InvariantCulture
$opts=@('make-shape',$Checkpoint,'--hidden',"$Width",'--qb',"$QB",'--l1-clip',$Clip.ToString('R',$inv))
if($DataFiles){
 $parts=@($DataFiles -split '\+'|ForEach-Object {$_.Trim()})
 foreach($part in $parts){
  if(-not $part -or -not(Test-Path -LiteralPath $part -PathType Leaf)){throw "Data file missing: $part"}
  $opts+=@('--data',(Resolve-Path -LiteralPath $part).Path)
 }
}
if($TrainerCommit){$opts+=@('--trainer-commit',$TrainerCommit)}
if(-not $Trainer){
 $target=Join-Path $PSScriptRoot 'build/shape-tools'
 Push-Location $repo
 try{
  & cargo build --release --locked --manifest-path coach4/trainer/Cargo.toml --no-default-features --target-dir $target
  if($LASTEXITCODE -ne 0){throw 'CPU-only shape verifier build failed'}
 }finally{Pop-Location}
 $exe=if($env:OS -eq 'Windows_NT'){'coach4-trainer.exe'}else{'coach4-trainer'}
 $Trainer=Join-Path $target ("release/"+$exe)
}
$Trainer=(Resolve-Path -LiteralPath $Trainer).Path
& $Trainer @opts
if($LASTEXITCODE -ne 0){throw 'Legacy shape verification failed; shape.json was not accepted'}
if(-not(Test-Path -LiteralPath (Join-Path $Checkpoint 'shape.json') -PathType Leaf)){throw 'Verifier did not write shape.json'}
Write-Host 'PASS: shape.json written after size, tensor/raw, exact quantisation and fixed-FEN evaluation checks. No training or matches.'
