# Presses the buttons of the installed add-on in a hidden Word, on a copy that is opened read-only.
#   powershell -File buttons.ps1 <file.docx> <folder for results> step step ...
# Steps: run:<button>   save:<name>   undo:<times>   select:<from>,<to>   column:<table>,<column>   pages   pdf:<name>   text:<from>,<to>
#        protect:<1 or 0>   track:<1 or 0>   font:<from>,<to>
param([string]$file, [string]$out, [Parameter(ValueFromRemainingArguments)][string[]]$steps)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$file = (Resolve-Path $file).Path; $out = (Resolve-Path $out).Path
$w = New-Object -ComObject Word.Application
if ($w.Visible -or $w.Documents.Count) { throw 'Word is in use' }
$d = $null
try {
    $w.DisplayAlerts = 0
    $d = $w.Documents.Open($file, $false, $true, $false)
    $avrojoy = $w.COMAddIns.Item('Avrojoy.Word').Object
    foreach ($step in $steps) {
        $do, $what = $step -split ':', 2
        $time = [Diagnostics.Stopwatch]::StartNew()
        $say = switch ($do) {
            'run' { $avrojoy.Run($what) }
            'save' { $d.SaveAs2([string](Join-Path $out "$what.docx"), 12) }
            'undo' { $d.Undo([int]$what) }
            'select' { $a, $b = $what -split ','; $d.Range([int]$a, [int]$b).Select() }
            'column' { $a, $b = $what -split ','; $d.Tables.Item([int]$a).Columns.Item([int]$b).Select() }
            'protect' { if ($what -eq '1') { $d.Protect(3) } else { $d.Unprotect() } }
            'track' { $d.TrackRevisions = $what -eq '1'; "changes marked: $($d.Revisions.Count)" }
            'font' { $a, $b = $what -split ','; $f = $d.Range([int]$a, [int]$b).Font; "$($f.Name) / $($f.NameBi), size $($f.Size) / $($f.SizeBi)" }
            'pdf' { $d.ExportAsFixedFormat([string](Join-Path $out "$what.pdf"), 17) }
            'pages' { $d.ComputeStatistics(2) }
            'text' { $a, $b = $what -split ','; $d.Range([int]$a, [int]$b).Text }
        }
        "{0,-22} {1,6:n1} s  {2}" -f $step, $time.Elapsed.TotalSeconds, ("$say" -replace "`n", ' / ' -replace "`r", ' / ')
    }
} finally {
    if ($d) { try { $d.Close(0) } catch {} }
    if (!$w.Documents.Count) { $w.NormalTemplate.Saved = $true; $w.Quit() } # a document that somebody else opened stays
}
