# The names and fields of the graphics events, from the manifests Windows has: writes events.json, which etw.py reads.
$all = @()
foreach ($n in 'Microsoft-Windows-DxgKrnl', 'Microsoft-Windows-Dwm-Core', 'Microsoft-Windows-Win32k', 'Microsoft-Windows-DXGI') {
  $p = Get-WinEvent -ListProvider $n
  foreach ($e in $p.Events) {
    $f = @()
    if ($e.Template) {
      try {
        foreach ($c in ([xml]$e.Template).template.ChildNodes) {
          if ($c.LocalName -eq 'data') { $f += , @($c.name, $c.inType, $c.count, $c.length) }
          elseif ($c.LocalName -eq 'struct') { $sub = @(); foreach ($y in $c.ChildNodes) { $sub += , @($y.name, $y.inType, $y.count, $y.length) }; $f += , @($c.name, 'struct', $c.count, $sub) }
        }
      } catch {}
    }
    $all += [pscustomobject]@{ g = $p.Id.ToString(); id = $e.Id; v = $e.Version; task = $e.Task.Name; op = $e.Opcode.Name; f = $f }
  }
}
$all | ConvertTo-Json -Depth 8 -Compress | Out-File -Encoding utf8 "$PSScriptRoot\events.json"
