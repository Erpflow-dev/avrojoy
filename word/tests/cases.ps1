# Small documents that each try one thing that could go wrong. Presses the installed buttons in a hidden Word.
#   powershell -File word\tests\cases.ps1 [part of a name]
param([string]$only = '')
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
/// What Word hands over when a ribbon button is pressed.
[ComVisible(true)] public class Control { public string Id { get; set; } }
/// Reads Avrojoy's questions and answers them.
public static class Box {
  delegate bool Each(IntPtr w, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr w, Each f, IntPtr p);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint id);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr w, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr w, uint m, IntPtr a, StringBuilder b);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr w, uint m, IntPtr a, IntPtr b);
  public static List<string> Said = new List<string>();
  static volatile bool stop; static Thread worker;
  static string Text(IntPtr w) { var s = new StringBuilder(2000); SendMessageW(w, 13, (IntPtr)2000, s); return s.ToString(); }
  static string Kind(IntPtr w) { var s = new StringBuilder(60); GetClassNameW(w, s, 60); return s.ToString(); }
  public static void Answer(int word, int[] answers) {
    Said.Clear(); stop = false; int next = 0; string last = null;
    worker = new Thread(() => { while (!stop) { Thread.Sleep(100); EnumWindows((w, p) => {
      uint id; GetWindowThreadProcessId(w, out id);
      if (id != word || !IsWindowVisible(w) || Kind(w) != "#32770" || !Text(w).StartsWith("Avrojoy")) return true;
      var text = ""; EnumChildWindows(w, (c, q) => { if (Kind(c) == "Static") text += Text(c); return true; }, IntPtr.Zero);
      if (w + text == last) return true; last = w + text; // Windows may give the next message the same number
      Said.Add(text.Replace("\r", "").Replace("\n", " / "));
      PostMessageW(w, 0x111, (IntPtr)(next < answers.Length ? answers[next++] : 2), IntPtr.Zero); return true; }, IntPtr.Zero); } });
    worker.IsBackground = true; worker.Start();
  }
  public static void Stop() { stop = true; worker.Join(); }
}
'@
$before = @(Get-Process WINWORD -ErrorAction SilentlyContinue | ForEach-Object Id)
$w = New-Object -ComObject Word.Application
if ($w.Visible -or $w.Documents.Count) { throw 'Word is in use' }
$word = (Get-Process WINWORD | Where-Object { $_.Id -notin $before }).Id
$a = $w.COMAddIns.Item('Avrojoy.Word').Object
function Control($id) { New-Object Control -Property @{ Id = $id } }
function Press($button, [int[]]$answers = @()) { [Box]::Answer($word, $answers); try { [void]$a.Press((Control $button)) } finally { [Box]::Stop() }; $script:said = $([Box]::Said) -join ' // ' }
function Font($from, $to) { $f = $d.Range($from, $to).Font; $f.Name }
function Put($text, $font) { $s.Font.Name = $font; $s.Font.NameBi = $font; $s.TypeText($text) }
$faults = 0
function Case($name, $wanted, $work) {
    if ($name -notlike "*$only*") { return }
    $script:d = $w.Documents.Add(); $script:s = $w.Selection
    try { $got = "$(& $work)" } catch { $got = "error: $($_.Exception.Message)" }
    if ($got -eq $wanted) { "ok     $name" } else { $script:faults++; "FAULT  $name`n         wanted: $wanted`n         got:    $got" }
    $d.Close(0)
}
$old = foreach ($list in 'BanglaFont', 'BijoyFont') { $c = Control $list; "$list=$($a.Label($c, $a.Chosen($c)))" }
try {
    $w.DisplayAlerts = 0
    [void]$a.Run('BanglaFont=Kalpurush'); [void]$a.Run('BijoyFont=SutonnyMJ')
    $normal = { param($font) $n = $d.Styles.Item(-1).Font; $n.Name = $font; $n.NameBi = $font; $n.Size = 11; $n.SizeBi = 16 }

    Case 'English in the font of the style stays English' 'Nikosh, 11, SutonnyMJ' {
        & $normal 'Nikosh'; $s.TypeText('আমি Microsoft Word 2010 ব্যবহার করি')
        [void]$a.Run('ToBijoy'); $r = $d.Range(5, 14); "$($r.Font.Name), $($r.Font.Size), $(Font 0 3)"
    }
    Case 'symbols between Bijoy letters stay' 'same symbols, ফোন' {
        Put ([string][char]0x2020 + 'dvb ') 'SutonnyMJ'; $s.InsertSymbol(0x28, 'Wingdings', $true); $s.InsertSymbol(-3844, 'Wingdings', $true); Put ' 01711' 'SutonnyMJ'
        $see = { ([regex]::Matches($d.Content.WordOpenXML, '<w:sym [^>]*>') | ForEach-Object Value) -join '' }; $x = & $see
        [void]$a.Run('ToUnicode'); "$(if ($x -and $x -eq (& $see)) {'same symbols'} else {"before $x after $(& $see)"}), $($d.Range(0, 3).Text)"
    }
    Case 'Send-ready to Unicode with Track Changes on' '0 marked, still on, Kalpurush' {
        Put 'Avwg evsjv Mvb' 'SutonnyMJ'
        $s.Font.Name = 'Siyam Rupali'; $s.Font.NameBi = 'Siyam Rupali'; $s.TypeText(' আমি'); $d.TrackRevisions = $true
        Press 'SendReady' 6, 6, 2
        "$($d.Revisions.Count) marked, $(if ($d.TrackRevisions) {'still on'} else {'off'}), $($d.Range(12, 14).Font.NameBi)"
    }
    Case 'Send-ready offers only a font that may go inside' 'no Siyam Rupali offered' {
        [void]$a.Run('BanglaFont=Siyam Rupali'); Put 'আমি' 'Siyam Rupali'; Press 'SendReady' 2; [void]$a.Run('BanglaFont=Kalpurush')
        if ($said -match 'in Siyam Rupali and put') { "offered: $said" } else { 'no Siyam Rupali offered' }
    }
    Case 'grouped text boxes in a header' 'আমি গান' {
        & $normal 'SutonnyMJ'; $h = $d.Sections.Item(1).Headers.Item(1)
        foreach ($i in 0, 1) { $b = $h.Shapes.AddTextbox(1, 50 + 200 * $i, 20, 150, 40); $b.Name = "box$i"; $b.TextFrame.TextRange.Text = ('Avwg', 'Mvb')[$i] }
        $g = $h.Shapes.Range(@('box0', 'box1')).Group(); $s.TypeText('evsjv')
        [void]$a.Run('ToUnicode'); (1..2 | ForEach-Object { $g.GroupItems.Item($_).TextFrame.TextRange.Text.Trim() }) -join ' '
    }
    Case 'text boxes on a drawing canvas' 'আমি গান' {
        & $normal 'SutonnyMJ'; $s.TypeText('evsjv'); $g = $d.Shapes.AddCanvas(50, 200, 400, 100)
        foreach ($i in 0, 1) { $b = $g.CanvasItems.AddTextbox(1, 10 + 200 * $i, 10, 150, 40); $b.TextFrame.TextRange.Text = ('Avwg', 'Mvb')[$i] }
        [void]$a.Run('ToUnicode'); (1..2 | ForEach-Object { $g.CanvasItems.Item($_).TextFrame.TextRange.Text.Trim() }) -join ' '
    }
    Case 'a selected shape without text' 'evsjv' {
        Put 'evsjv' 'SutonnyMJ'; $b = $d.Shapes.AddShape(1, 50, 200, 100, 50); $b.Select()
        $script:said = $a.Run('ToUnicode'); $d.Range(0, 5).Text
    }
    Case 'an unknown code after converted text keeps only itself' 'আমি in Kalpurush, unknown in SutonnyMJ' {
        & $normal 'SutonnyMJ'; $s.TypeText("Avwg$([char]0x17D)Mvb"); $d.Range(4, 5).Font.Name = 'SutonnyMJ'; [void]$a.Run('ToUnicode')
        "$($d.Range(0, 3).Text) in $($d.Range(0, 3).Font.Name), unknown in $($d.Range(3, 4).Font.Name)"
    }
    Case 'a page number after converted text' 'গান in Kalpurush, number in SutonnyMJ' {
        & $normal 'SutonnyMJ'; $s.TypeText('Mvb'); [void]$d.Fields.Add($s.Range, 33); [void]$a.Run('ToUnicode')
        "$($d.Range(0, 3).Text) in $($d.Range(0, 3).Font.Name), number in $($d.Fields.Item(1).Result.Font.Name)"
    }
    Case 'bookmarks and comments, also on one letter' '2 bookmarks ক গঘ, 2 comments L গঘ, 1 stayed' {
        Put 'KLMN' 'SutonnyMJ'; [void]$d.Bookmarks.Add('one', $d.Range(0, 1)); [void]$d.Bookmarks.Add('two', $d.Range(2, 4)); [void]$d.Comments.Add($d.Range(1, 2), 'x'); [void]$d.Comments.Add($d.Range(2, 4), 'x')
        $say = $a.Run('ToUnicode'); "$($d.Bookmarks.Count) bookmarks $($d.Bookmarks.Item('one').Range.Text) $($d.Bookmarks.Item('two').Range.Text), $($d.Comments.Count) comments $($d.Comments.Item(1).Scope.Text) $($d.Comments.Item(2).Scope.Text), $(if ($say -match '1 character could not') { '1 stayed' })"
    }
    Case 'a selected block changes only itself' 'refused, nothing changed' {
        Put "Avwg Mvb`rAvwg Mvb" 'SutonnyMJ'; [void]$s.HomeKey(6); $s.ColumnSelectMode = $true; [void]$s.MoveRight(1, 4); [void]$s.MoveDown(5, 1)
        $say = $a.Run('ToUnicode'); $s.ColumnSelectMode = $false; if ($say -match 'A block' -and $d.Range(0, 4).Text -eq 'Avwg') { 'refused, nothing changed' } else { $say }
    }
    Case 'a tracked change only in a footnote' 'refused' {
        Put 'Avwg' 'SutonnyMJ'; $f = $d.Footnotes.Add($s.Range); $d.TrackRevisions = $true; $f.Range.Text = 'Mvb'; $d.TrackRevisions = $false
        $say = $a.Run('ToUnicode'); if ($say -match 'tracked changes') { 'refused' } else { $say }
    }
    Case 'a tracked change only in a header' 'refused' {
        Put 'Avwg' 'SutonnyMJ'; $d.TrackRevisions = $true; $d.Sections.Item(1).Headers.Item(1).Range.Text = 'Mvb'; $d.TrackRevisions = $false
        $say = $a.Run('ToUnicode'); if ($say -match 'tracked changes') { 'refused' } else { $say }
    }
    Case 'fields to fill in: a list and a locked field stay' 'গান, list Avwg in SutonnyMJ, 2 locked fields' {
        & $normal 'SutonnyMJ'; $s.TypeText('Mvb ')
        foreach ($kind in 4, 6, 1) { $d.Content.InsertParagraphAfter(); $r = $d.Content; $r.Collapse(0); $c = $d.ContentControls.Add($kind, $r); if ($kind -eq 4) { [void]$c.DropdownListEntries.Add('Avwg'); $c.DropdownListEntries.Item(1).Select() } }
        $c.Range.Text = 'evsjv'; $c.LockContents = $true; $say = $a.Run('ToUnicode'); $l = $d.ContentControls.Item(1).Range
        "$($d.Range(0, 3).Text), list $($l.Text) in $($l.Font.Name), $([regex]::Match($say, '\d locked fields').Value)"
    }
    Case 'a table inside a table' 'আমি গান' {
        & $normal 'SutonnyMJ'; $t = $d.Tables.Add($s.Range, 1, 1); $t.Cell(1, 1).Range.Text = 'Avwg'; $r = $t.Cell(1, 1).Range; $r.InsertParagraphAfter(); $r.Collapse(0); [void]$r.Move(1, -1)
        $i = $d.Tables.Item(1).Cell(1, 1).Tables.Add($r, 1, 1); $i.Cell(1, 1).Range.Text = 'Mvb'; [void]$a.Run('ToUnicode')
        "$($d.Range(0, 5).Text.Substring(0, 3)) $($d.Tables.Item(1).Tables.Item(1).Cell(1, 1).Range.Text.Substring(0, 3))"
    }
    Case 'the question for characters without a meaning' 'asked' {
        Put "Avwg$([char]0x17D) Mvb$([char]0x17D) K" 'SutonnyMJ'; $d.Content.Font.Name = 'SutonnyMJ'; Press 'ToUnicode' 6, 2
        if ($said -match '1 of 2 is now selected.*//.*2 of 2') { 'asked' } else { $said }
    }
    Case 'the question for Track Changes' 'asked, 0 marked, on' {
        Put 'Avwg' 'SutonnyMJ'; $d.TrackRevisions = $true; Press 'ToUnicode' 6
        "$(if ($said -match 'Track Changes is on') {'asked'}), $($d.Revisions.Count) marked, $(if ($d.TrackRevisions) {'on'})"
    }
    Case 'older SutonnyMJ codes' 'রুপ পর্যন্ত ১০-২০' {
        Put "i$([char]0x201C)c ch$([char]0xA9)$([char]0x161)$([char]0x2014) 10$([char]0xD0)20" 'SutonnyMJ'; [void]$a.Run('ToUnicode'); $d.Content.Text.Trim()
    }
    Case 'a Bijoy font with other codes is left alone' 'Avwg' { Put 'Avwg' 'Kalpurush ANSI'; [void]$a.Run('ToUnicode'); $d.Content.Text.Trim() }
    Case 'numbers in names stay' 'A4 ১২' { Put 'A4 12' 'Calibri'; [void]$a.Run('BanglaFigures'); $d.Content.Text.Trim() }
    "$faults faults"
} finally {
    foreach ($o in $old) { [void]$a.Run($o) }
    if (!$w.Documents.Count) { $w.NormalTemplate.Saved = $true; $w.Quit() } # a document that somebody else opened stays
}
exit $faults
