# Corsair's own library for its lights (the iCUE SDK, MIT licence), out of their Python package, checked, and put in $to
# with its licence. couch runs without it; only Corsair's lights don't join in then.
param([string]$to)
$ErrorActionPreference = "Stop"
$v = "4.0.84"
python -m pip download "cuesdk==$v" --no-deps --quiet -d icue
$w = "icue/cuesdk-$v-py3-none-any.whl"
if ((Get-FileHash $w).Hash -ne "b079fa25eb1c0dd0a5618c1be4b586af0620ece697161536387bae01f46f9003") { throw "not the file it should be" }
Copy-Item $w icue/w.zip
Expand-Archive icue/w.zip -DestinationPath icue/x -Force
Copy-Item icue/x/cuesdk/bin/iCUESDK.x64_2019.dll $to
Copy-Item "icue/x/cuesdk-$v.dist-info/LICENSE" (Join-Path $to "iCUESDK-LICENSE.txt")
