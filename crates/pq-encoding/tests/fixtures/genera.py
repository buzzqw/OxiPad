"""Genera i campioni di encoding e l'oracolo `chardet` per `tests/detect.rs`.

Solo fixture: né Python né `chardet` sono dipendenze del crate. Si rilancia a
mano (`python3 genera.py`) quando si cambia il corpus; i file `.bin` e
`chardet.tsv` sono versionati.

Colonne di `chardet.tsv`: nome, etichetta attesa (encoding_rs), encoding e
confidenza di `chardet.detect` sul campione mirato della 2.3.0
(`FileManager._encoding_sample`), versione di chardet.
"""

import pathlib
import sys

import chardet

QUI = pathlib.Path(__file__).resolve().parent

IT = (
    "Perché la città è più bella d'inverno? Così diceva l'università: "
    "caffè, perciò, virtù, già, però. Lo scrittore andò a Forlì e "
    "tornò più tardi con un'idea: «È qui che si vive bene», disse.\n"
)
FR = "Ça été un été très chaud à Noël; où êtes-vous allé, garçon?\n"
EURO = "Il prezzo è di 15 € — “citazione” tra virgolette… fatto.\n"
JA = (
    "日本語のテキストです。これはエンコーディング検出のテストです。"
    "東京都は日本の首都であり、多くの人々が住んでいます。\n"
)
ZH = (
    "这是一个中文文本示例，用于测试编码检测。北京是中华人民共和国的首都，"
    "有着悠久的历史和灿烂的文化。\n"
)
# Un carattere fuori da GBK: in GB18030 diventa una sequenza a quattro byte.
ZH_4BYTE = ZH + "罕见字：𠀀，以及欧元符号。\n"
RU = "Это пример русского текста для проверки определения кодировки.\n"


def sample(raw: bytes, limit: int = 8192) -> bytes:
    """Port di FileManager._encoding_sample."""
    if raw.isascii():
        return raw[:limit]
    lines, size = [], 0
    for line in raw.split(b"\n"):
        if size >= limit:
            break
        if not line.isascii():
            lines.append(line)
            size += len(line) + 1
    return b"\n".join(lines)


CASI = [
    # nome, bytes, etichetta attesa
    ("vuoto", b"", "UTF-8"),
    ("ascii", b"Hello world\nplain ASCII text\r\n" * 4, "UTF-8"),
    ("utf8", (IT + JA).encode("utf-8"), "UTF-8"),
    ("utf8_bom", (IT * 2).encode("utf-8-sig"), "UTF-8"),
    ("utf16le_bom", b"\xff\xfe" + (IT + JA).encode("utf-16-le"), "UTF-16LE"),
    ("utf16be_bom", b"\xfe\xff" + (IT + JA).encode("utf-16-be"), "UTF-16BE"),
    ("utf16le_nobom", (IT * 2).encode("utf-16-le"), "UTF-16LE"),
    ("utf32le_bom", (IT + JA).encode("utf-32"), "UTF-32LE"),
    ("utf32be_bom", b"\x00\x00\xfe\xff" + (IT + JA).encode("utf-32-be"), "UTF-32BE"),
    ("latin1_it", (IT * 3).encode("latin-1"), "windows-1252"),
    ("latin1_fr", (FR * 3).encode("latin-1"), "windows-1252"),
    ("latin1_corto", "caffè\n".encode("latin-1"), "windows-1252"),
    ("cp1252_euro", (IT + EURO * 2).encode("cp1252"), "windows-1252"),
    ("shift_jis", (JA * 3).encode("shift_jis"), "Shift_JIS"),
    ("gbk", (ZH * 3).encode("gbk"), "GBK"),
    ("gb18030", (ZH_4BYTE * 2).encode("gb18030"), "gb18030"),
    ("cp1251", (RU * 3).encode("cp1251"), "windows-1251"),
    ("koi8r", (RU * 3).encode("koi8-r"), "KOI8-U"),  # DIV-016
]


def main() -> None:
    righe = []
    for nome, dati, atteso in CASI:
        (QUI / f"{nome}.bin").write_bytes(dati)
        r = chardet.detect(sample(dati))
        enc = r.get("encoding") or "-"
        conf = r.get("confidence") or 0.0
        righe.append(f"{nome}\t{atteso}\t{enc}\t{conf:.2f}")
    testa = f"# nome\tatteso\tchardet\tconfidenza\t(chardet {chardet.__version__})"
    (QUI / "chardet.tsv").write_text(testa + "\n" + "\n".join(righe) + "\n")
    print("\n".join(righe), file=sys.stderr)


if __name__ == "__main__":
    main()
