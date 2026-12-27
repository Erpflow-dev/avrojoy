# Makes a Word file in Bijoy with everything that must survive a conversion: sizes, bold, colour, table, header, footer,
# notes, text box, pictures, link, lists, page number, contents list, bookmark, comment, columns.
#   powershell -File mixed.ps1 <new file.docx> <picture.png>
param([string]$out, [string]$picture)
$ErrorActionPreference = 'Stop'
$e = [string][char]0x2021                                   # the sign for e
$desh = 'evsjv' + $e + '`k'                                 # Bangladesh
$ami = 'Avwg'; $gan = 'Mvb MvB'; $boi = 'eB co' + 'wQ'
$w = New-Object -ComObject Word.Application
if ($w.Visible -or $w.Documents.Count) { throw 'Word is in use' }
$d = $null
try {
    $w.DisplayAlerts = 0
    $w.Options.AutoFormatAsYouTypeReplaceQuotes = $w.Options.AutoFormatAsYouTypeReplaceQuotes
    $d = $w.Documents.Add()
    $n = $d.Styles.Item(-1).Font; $n.Name = 'SutonnyMJ'; $n.Size = 14
    $h = $d.Styles.Item(-2).Font; $h.Name = 'SutonnyMJ'; $h.Size = 20; $h.Bold = 1
    $s = $w.Selection
    $plain = { $s.Font.Reset(); $s.Font.Name = 'SutonnyMJ' }
    $s.Style = $d.Styles.Item(-2); $s.TypeText("wk$([char]0xB6)v $desh"); $s.TypeParagraph()
    $s.Style = $d.Styles.Item(-1)
    $s.TypeText("$ami "); $s.Font.Bold = 1; $s.TypeText($desh); $s.Font.Bold = 0; $s.TypeText(' ')
    $s.Font.Italic = 1; $s.Font.Size = 18; $s.TypeText($gan); & $plain; $s.TypeText(' ')
    $s.Font.Color = 255; $s.TypeText($boi); & $plain; $s.TypeText("`t")
    $s.Font.Underline = 1; $s.TypeText($ami); & $plain; $s.TypeText(' ')
    $s.Font.Name = 'Calibri'; $s.TypeText('Microsoft Word 2010'); & $plain; $s.TypeText(" 123| ")
    # one letter in two formats: its sign is bold, the letter is not
    $s.TypeText('evsjv'); $s.Font.Bold = 1; $s.TypeText($e); $s.Font.Bold = 0; $s.TypeText('`k ')
    $s.Font.Superscript = 1; $s.TypeText('Kg'); & $plain; $s.Font.StrikeThrough = 1; $s.TypeText($gan); & $plain
    $s.TypeText([string][char]11 + $ami); $s.TypeParagraph()
    foreach ($kind in 1, 2) {
        $from = $s.Start
        foreach ($i in 1..3) { $s.TypeText("$ami $desh"); $s.TypeParagraph() }
        $r = $d.Range($from, $s.Start - 1)
        if ($kind -eq 1) { $r.ListFormat.ApplyBulletDefault() } else { $r.ListFormat.ApplyNumberDefault() }
        $s.EndKey(6) | Out-Null; $s.Range.ListFormat.RemoveNumbers()
    }
    $s.ParagraphFormat.Reset()
    $t = $d.Tables.Add($s.Range, 2, 3); $t.Borders.Enable = 1
    foreach ($i in 1..2) { foreach ($j in 1..3) { $c = $t.Cell($i, $j).Range; $c.Text = "$desh $i$j"; $c.Font.Size = 10 + $j * 2; $c.Font.Bold = $i - 1 } }
    $s.EndKey(6) | Out-Null; $s.TypeParagraph()
    $s.TypeText("$gan "); $s.InlineShapes.AddPicture($picture) | Out-Null; $s.TypeText(" $ami "); $s.TypeParagraph()
    $link = $d.Hyperlinks.Add($s.Range, 'https://example.com/', '', '', $desh); $s.EndKey(6) | Out-Null; & $plain; $s.TypeText(" $ami"); $s.TypeParagraph()
    $p = $s.Start; $s.TypeText("$ami $gan"); $d.Bookmarks.Add('place', $d.Range($p, $p + 4)) | Out-Null
    $d.Comments.Add($d.Range($p + 5, $p + 8), $desh) | Out-Null; $s.TypeParagraph()
    $s.TypeText($desh); $note = $d.Footnotes.Add($s.Range); $note.Range.Font.Name = 'SutonnyMJ'; $note.Range.Text = "$gan $desh"
    $s.EndKey(6) | Out-Null; $s.TypeText(" $ami"); $note = $d.Endnotes.Add($s.Range); $note.Range.Font.Name = 'SutonnyMJ'; $note.Range.Text = $gan
    $s.EndKey(6) | Out-Null; $s.TypeParagraph()
    $box = $d.Shapes.AddTextbox(1, 300, 400, 150, 60, $s.Range); $box.TextFrame.TextRange.Text = "$desh $gan"; $box.TextFrame.TextRange.Font.Size = 16
    $d.Shapes.AddPicture($picture, $false, $true, 20, 420, 40, 40, $s.Range) | Out-Null
    $s.InsertBreak(7)
    $s.TypeText($ami); $s.TypeParagraph()
    $f = $d.Sections.Item(1).Headers.Item(1).Range; $f.Text = "$desh $ami"; $f.Font.Size = 11
    $f = $d.Sections.Item(1).Footers.Item(1).Range; $f.Text = 'c' + [char]0x201E + 'ôv '; $f.Font.Name = 'SutonnyMJ'; $f.Collapse(0); $d.Fields.Add($f, 33) | Out-Null
    $s.EndKey(6) | Out-Null; $d.TablesOfContents.Add($s.Range) | Out-Null
    $s.EndKey(6) | Out-Null; $s.InsertBreak(3); $s.PageSetup.TextColumns.SetCount(2); $s.TypeText("$gan $gan")
    $d.SaveAs2([string]$out, 12)
    "pages $($d.ComputeStatistics(2)), characters $($d.Content.End), notes $($d.Footnotes.Count)+$($d.Endnotes.Count), pictures $($d.InlineShapes.Count)+$($d.Shapes.Count), fields $($d.Fields.Count)"
} finally {
    if ($d) { try { $d.Close(0) } catch {} }
    if (!$w.Documents.Count) { $w.NormalTemplate.Saved = $true; $w.Quit() } # a document that somebody else opened stays
}
