# Optimise every Life-like table here, from the table and from GHL's adder tree, with several
# seeds, three runs at a time at idle priority. Runs land in runs/<rule>/<start>_s<seed>.
param([int]$seconds = 180, [int]$atonce = 3, [int[]]$seeds = @(3, 4, 5))
Set-Location C:\git\rust\hutton32-gpu\research\out\life
$jobs = @()
foreach ($t in Get-ChildItem tables\*.table) {
  $n = $t.BaseName
  foreach ($s in $seeds) {
    $jobs += ,@("runs\$n\table_s$s", @("tables/$n.table", '--seconds', "$seconds", '--threads', '1', '--seed', "$s", '--out', "runs/$n/table_s$s"))
    if (Test-Path "adder\nets\$n.netlist") {
      $jobs += ,@("runs\$n\adder_s$s", @("tables/$n.table", '--from', "adder/nets/$n.netlist", '--seconds', "$seconds", '--threads', '1', '--seed', "$s", '--out', "runs/$n/adder_s$s"))
    }
  }
}
for ($i = 0; $i -lt $jobs.Count; $i += $atonce) {
  $ps = @()
  foreach ($j in $jobs[$i..([Math]::Min($i + $atonce, $jobs.Count) - 1)]) {
    New-Item -ItemType Directory -Force $j[0] | Out-Null
    $p = Start-Process -FilePath .\r2n.exe -ArgumentList $j[1] -NoNewWindow -PassThru -RedirectStandardOutput "$($j[0])\run.txt" -RedirectStandardError "$($j[0])\log.txt"
    $p.PriorityClass = 'Idle'
    $ps += $p
  }
  foreach ($p in $ps) { $p.WaitForExit() }
}
"done: $($jobs.Count) runs"
