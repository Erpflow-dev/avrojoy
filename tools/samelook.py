"""Compares two Word files and says what differs, apart from the names of Bangla fonts.

    python -I tools/samelook.py before.docx after.docx [--text]

Every piece of text is compared by what is seen: size, bold and italic come from the set that Word uses for that
text (it keeps one for English letters and one for Bangla), everything else from the piece itself. Also compared:
paragraphs, tables, pictures, text boxes, links, fields, notes, bookmarks, comments, lists and page setup.
With --text the letters must be the same too. Ends with 1 when something differs.
"""

import re
import sys
import zipfile
import xml.etree.ElementTree as ET

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
VISIBLE = {"sz": "24", "b": "0", "i": "0"}
PARTS = re.compile(r"word/(document|header\d*|footer\d*|footnotes|endnotes|comments)\.xml$")


def name(e):
    return e.tag.split("}")[1]


def font(look, c):
    """The font of a letter; all Bangla fonts count as one. English letters in a Unicode font are not Bangla."""
    bangla = "\u0980" <= c <= "\u09ff"
    f = look.get("cs font" if bangla else "ascii font", "theme")
    if bangla or re.search(r"(?<!O)MJ$|^AdarshaLipi", f):
        return "Bangla"
    if re.search(r"OMJ$|^(Kalpurush|Nikosh.*|SolaimanLipi|Siyam Rupali|Nirmala UI|Vrinda)$", f):
        return "English in a Bangla font" if c.isascii() and c.isalpha() else "Bangla"
    return f


def value(e):
    v = e.get(W + "val")
    return {None: "1", "true": "1", "on": "1", "false": "0", "off": "0"}.get(v, v)


def props(rpr):
    out = {}
    for e in () if rpr is None else rpr:
        if name(e) == "rFonts":
            for which in ("ascii", "cs"):
                if e.get(W + which) or e.get(W + ("asciiTheme" if which == "ascii" else "cstheme")):
                    out[which + " font"] = e.get(W + which) or "theme"
        else:
            out[name(e)] = value(e) if len(e.attrib) < 2 else str(sorted(e.attrib.items()))
    return out


class File:
    def __init__(self, path):
        self.zip = zipfile.ZipFile(path)
        styles = ET.fromstring(self.zip.read("word/styles.xml"))
        self.base = props(styles.find(f"{W}docDefaults/{W}rPrDefault/{W}rPr"))
        self.styles, self.parents, self.normal = {}, {}, None
        for s in styles.iter(W + "style"):
            key = s.get(W + "styleId")
            self.styles[key] = props(s.find(W + "rPr"))
            based = s.find(W + "basedOn")
            self.parents[key] = None if based is None else based.get(W + "val")
            if s.get(W + "default") == "1" and s.get(W + "type") == "paragraph":
                self.normal = key

    def style(self, key):
        if key not in self.styles:
            return {}
        return self.style(self.parents[key]) | self.styles[key]

    def pieces(self):
        """(part, what it looks like, text) for everything in the file, equal neighbours joined."""
        out = []
        for part in sorted(n for n in self.zip.namelist() if PARTS.match(n)):
            root = ET.fromstring(self.zip.read(part))
            kind = PARTS.match(part)[1].rstrip("0123456789")
            self.walk(root, kind, {}, out)
        return out

    def add(self, out, part, look, text):
        if text and out and out[-1][:2] == [part, look] and not look.startswith("<"):
            out[-1][2] += text
        else:
            out.append([part, look, text])

    def walk(self, e, part, around, out):
        for x in e:
            tag = name(x)
            if tag == "p":
                ppr = x.find(W + "pPr")
                key = None if ppr is None or ppr.find(W + "pStyle") is None else ppr.find(W + "pStyle").get(W + "val")
                clean = b"" if ppr is None else re.sub(rb"<ns\d+:rPr>.*?</ns\d+:rPr>|<ns\d+:rPr ?/>", b"", ET.tostring(ppr), flags=re.S)
                self.add(out, part, "<paragraph " + re.sub(r"ns\d+:|xmlns\S+|</?ns\d+:pPr[^>]*>| ?ns\d+:rsid\w*=\"[^\"]*\"", "", clean.decode()).strip(), "")
                self.walk(x, part, self.base | self.style(key or self.normal), out)
            elif tag == "r":
                rpr = x.find(W + "rPr")
                own = props(rpr)
                look = around | self.style(own.get("rStyle")) | own
                self.run(x, part, look, out)
            elif tag in ("pPr", "rPr", "proofErr", "lastRenderedPageBreak"):
                continue
            elif tag == "AlternateContent":
                self.walk(x[0], part, around, out)  # the newer of the two forms
            elif tag in ("tblPr", "tblGrid", "trPr", "tcPr", "sectPr", "bookmarkStart", "bookmarkEnd", "commentRangeStart", "commentRangeEnd"):
                self.add(out, part, "<" + tag + " " + self.clean(x), "")
            else:
                if tag in ("hyperlink", "fldSimple", "tbl", "tr", "tc", "ins", "del", "footnote", "endnote", "comment"):
                    self.add(out, part, "<" + tag + " " + str(sorted((k.split("}")[-1], v) for k, v in x.attrib.items() if not re.search("rsid|date|paraId|textId", k, re.I))), "")
                self.walk(x, part, around, out)

    def clean(self, e):
        text = re.sub(r' ?(ns\d+:rsid\w*|xmlns:ns\d+)="[^"]*"', "", ET.tostring(e).decode())
        return re.sub(r"<ns\d+:tblLook[^>]*>|ns\d+:", "", text).strip()  # tblLook: Word rewrites it at every save

    def run(self, r, part, look, out):
        skip = {"ascii font", "cs font", "lang", "noProof", "rStyle", "szCs", "bCs", "iCs", "cs", "rtl", "webHidden"}
        rest = " ".join(f"{k}={v}" for k, v in sorted(look.items()) if k not in skip and k not in VISIBLE and v not in ("0", "none"))
        if look.get("rStyle"):
            rest += " style=" + look["rStyle"]
        for x in r:
            tag = name(x)
            if tag == "t":
                for c in x.text or "":
                    cs = "Cs" if "\u0980" <= c <= "\u09ff" else ""
                    seen = " ".join(f"{k}={look.get(k + cs, d)}" for k, d in VISIBLE.items())
                    self.add(out, part, f"{font(look, c)} {seen} {rest}", c)
            elif tag == "instrText":
                if out and out[-1][1] == "<field code":  # Word may keep one code in several pieces
                    out[-1][2] += x.text or ""
                else:
                    self.add(out, part, "<field code", x.text or "")
            elif tag in ("rPr", "lastRenderedPageBreak"):
                continue
            elif tag in ("drawing", "pict", "object", "AlternateContent"):
                size = re.findall(r'extent cx="(\d+)" cy="(\d+)"', re.sub(r"ns\d+:", "", ET.tostring(x).decode()))[:1]
                self.add(out, part, f"<{tag} {size}", "")
                for box in x.iter(W + "txbxContent"):
                    self.walk(box, part + " box", {}, out)
                    break
            else:
                self.add(out, part, f"<{tag} {self.clean(x)}", "")


def compare(before, after, same_text):
    a, b = File(before).pieces(), File(after).pieces()
    # Spaces and signs may be cut differently between two runs, so only pieces with letters or marks count.
    keep = lambda ps: [p for p in ps if p[1].startswith("<") or p[2].strip()]
    a, b = keep(a), keep(b)
    wrong = 0
    for i in range(max(len(a), len(b))):
        x, y = (p[i] if i < len(p) else ["", "nothing", ""] for p in (a, b))
        if x[:2] != y[:2] or (same_text or x[1] == "<field code") and x[2] != y[2]:
            wrong += 1
            if wrong <= 8:
                print(f"piece {i} in {x[0] or y[0]}:\n  before {x[1][:200]} {x[2][:60]!r}\n  after  {y[1][:200]} {y[2][:60]!r}")
            if x[:2] != y[:2]:
                break  # what follows is only shifted
    print(f"{len(a)} pieces before, {len(b)} after, {'no difference' if not wrong else f'{wrong} differences shown or more'}")
    return wrong


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(1 if compare(sys.argv[1], sys.argv[2], "--text" in sys.argv) else 0)
