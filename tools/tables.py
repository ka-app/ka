"""CSV, TSV et Excel : une ligne = un passage qui répète les titres et garde son emplacement."""

import csv
import datetime
import io

# shortcut: au-delà, le reste du tableau est signalé comme non lu ; calculs et filtres viendront avec SQLite.
MAX_ROWS = 20_000


def clean(value):
    return " ".join(str(value).split())


def letter(index):
    name = ""
    index += 1
    while index:
        index, rest = divmod(index - 1, 26)
        name = chr(65 + rest) + name
    return name


def numeric(text):
    return text.replace(" ", "").replace(" ", "").replace(" ", "").replace(",", ".").strip("€$%").replace(".", "", 1).lstrip("-").isdigit()


def has_header(rows):
    first = [cell for cell in rows[0] if cell]
    return len(rows) > 1 and len(first) >= 2 and not any(numeric(cell) for cell in first)


def block_passages(rows, where, cells):
    """rows : liste de (numéro de ligne, première colonne, valeurs)."""
    values = [row[2] for row in rows]
    titled = has_header(values)
    width = max(len(row) for row in values)
    titles = [(values[0][i] if titled and i < len(values[0]) and values[0][i] else "") for i in range(width)]
    out = []
    for number, first, row in rows[1 if titled else 0:]:
        filled = [i for i, cell in enumerate(row) if cell]
        if not filled:
            continue
        text = " ; ".join(f"{titles[i] or 'colonne ' + letter(first + i)} : {row[i]}" for i in filled)
        place = f"{where}ligne {number}"
        if cells:
            place += f", cellules {letter(first + filled[0])}{number}:{letter(first + filled[-1])}{number}"
        # Les cellules immenses sont découpées en gardant leur emplacement.
        for start in range(0, len(text), 2800):
            out.append({"text": f"{text[start:start + 2800]} ({place})"})
    if titled and not out:
        out.append({"text": f"{' ; '.join(t for t in titles if t)} ({where}ligne {rows[0][0]})"})
    return out


def result(passages, notes):
    return {"passages": passages, "warning": " ".join(notes)} if notes else passages


def csv_job(data, name):
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError:
        text = data.decode("cp1252")  # export Excel français classique
    if "\x00" in text:
        raise ValueError("Ce fichier n’est pas un tableau texte lisible.")
    if name.lower().endswith(".tsv"):
        delimiter = "\t"
    else:
        head = next((line for line in text.splitlines() if line.strip()), "")
        try:
            delimiter = csv.Sniffer().sniff(text[:8192], delimiters=",;\t|").delimiter
        except csv.Error:
            delimiter = max(",;\t|", key=head.count)
    csv.field_size_limit(10_000_000)
    rows, notes = [], []
    # Le numéro annoncé est celui de l'enregistrement, identique à la ligne vue dans un tableur.
    for number, row in enumerate(csv.reader(io.StringIO(text, newline=""), delimiter=delimiter), 1):
        cells = [clean(cell) for cell in row]
        if not any(cells):
            continue
        if len(rows) > MAX_ROWS:
            notes.append(f"Tableau lu en partie : seules les {MAX_ROWS} premières lignes sont prises en compte.")
            break
        rows.append((number, 0, cells))
    return result(block_passages(rows, "", False) if rows else [], notes)


def format_cell(cell):
    value = cell.value
    if value is None:
        return ""
    if isinstance(value, bool):
        return "oui" if value else "non"
    if isinstance(value, datetime.datetime):
        return value.strftime("%d/%m/%Y" if value.time() == datetime.time() else "%d/%m/%Y %H:%M")
    if isinstance(value, (datetime.date, datetime.time)):
        return value.strftime("%d/%m/%Y") if isinstance(value, datetime.date) else value.strftime("%H:%M")
    if isinstance(value, (int, float)):
        style = cell.number_format or ""
        decimals = len(style.split(".", 1)[1]) - len(style.split(".", 1)[1].lstrip("0")) if "." in style else None
        if "%" in style:
            return f"{value * 100:.{decimals or 0}f} %"
        text = f"{value:.{decimals}f}" if decimals is not None else (str(int(value)) if float(value).is_integer() else f"{round(value, 10)}")
        for sign in ("€", "£", "CHF", "$"):
            # "[$€-40C]" est un format euro : le $ n'est là que pour la syntaxe.
            if sign in style.replace("[$", "["):
                return f"{text} {sign}"
        return text
    return clean(value)


def split_runs(flags):
    """Intervalles [début, fin[ des éléments vrais consécutifs."""
    runs, start = [], None
    for index, flag in enumerate([*flags, False]):
        if flag and start is None:
            start = index
        elif not flag and start is not None:
            runs.append((start, index))
            start = None
    return runs


def sheet_blocks(grid):
    """Sépare les tableaux d'une feuille par les lignes puis les colonnes vides."""
    for top, bottom in split_runs([any(row) for row in grid]):
        width = max(len(row) for row in grid[top:bottom])
        columns = [any(c < len(row) and row[c] for row in grid[top:bottom]) for c in range(width)]
        for left, right in split_runs(columns):
            block = [(top + i + 1, left, [row[c] if c < len(row) else "" for c in range(left, right)])
                     for i, row in enumerate(grid[top:bottom])]
            # Un tableau voisin peut être plus court ou commencer plus bas.
            yield [row for row in block if any(row[2])]


def xlsx_job(data):
    import openpyxl

    values = openpyxl.load_workbook(io.BytesIO(data), data_only=True)
    formulas = openpyxl.load_workbook(io.BytesIO(data), data_only=False)
    passages, notes, count = [], [], 0
    for sheet in values.worksheets:
        if sheet.sheet_state != "visible":
            notes.append(f"Feuille masquée non lue : « {sheet.title} ».")
            continue
        if sheet.max_row > MAX_ROWS or sheet.max_column > 200:
            notes.append(f"Feuille « {sheet.title} » lue en partie (limite de {MAX_ROWS} lignes et 200 colonnes).")
        raw = formulas[sheet.title]
        grid, missing = [], []
        for row in sheet.iter_rows(max_row=min(sheet.max_row, MAX_ROWS), max_col=min(sheet.max_column, 200)):
            line = []
            for cell in row:
                if cell.value is None:
                    source = raw.cell(cell.row, cell.column).value
                    if isinstance(source, str) and source.startswith("="):
                        missing.append(cell.coordinate)
                        line.append("formule sans résultat enregistré")
                        continue
                line.append(format_cell(cell))
            grid.append(line)
        for area in sheet.merged_cells.ranges:
            top, left = area.min_row - 1, area.min_col - 1
            if top >= len(grid) or left >= len(grid[top]):
                continue
            for r in range(top, min(area.max_row, len(grid))):
                for c in range(left, min(area.max_col, len(grid[r]))):
                    grid[r][c] = grid[top][left]
        if missing:
            notes.append(f"Feuille « {sheet.title} » : {len(missing)} formule(s) sans résultat enregistré ({', '.join(missing[:5])}).")
        for block in sheet_blocks(grid):
            # Une ligne de titre seule au-dessus d'un tableau (souvent fusionnée) précède les en-têtes.
            title = ""
            while len(block) > 2 and len(set(filter(None, block[0][2]))) == 1:
                title = next(filter(None, block[0][2]))
                block = block[1:]
            where = f"feuille « {sheet.title} », " + (f"tableau « {title} », " if title else "")
            passages.extend(block_passages(block, where, True))
            count += len(block)
        if sheet._charts or sheet._images:
            notes.append(f"Feuille « {sheet.title} » : graphiques et images non lus.")
    if len(passages) > MAX_ROWS:
        passages = passages[:MAX_ROWS]
        notes.append(f"Classeur lu en partie : {MAX_ROWS} lignes au maximum.")
    return result(passages, notes)


def selftest():
    one = csv_job("Article;Quantité\nChaises;12\n\n\"Table\nbasse\";4\n".encode("cp1252"), "a.csv")
    assert [p["text"] for p in one] == ["Article : Chaises ; Quantité : 12 (ligne 2)", "Article : Table basse ; Quantité : 4 (ligne 4)"], one
    long = csv_job(("projet,valeur\n" + "".join(f"P{i},{i}\n" for i in range(500))).encode(), "b.csv")
    assert long[-1]["text"] == "projet : P499 ; valeur : 499 (ligne 501)"
    import openpyxl

    book = openpyxl.Workbook()
    sheet = book.active
    sheet.title = "Ventes"
    sheet.append(["Devis 2026"])
    sheet.merge_cells("A1:C1")
    sheet.append(["Client", "Montant", "Taux"])
    sheet.append(["Rivage", 4500, 0.2])
    sheet["B3"].number_format = '#,##0 "€"'
    sheet["C3"].number_format = "0%"
    sheet.append(["Atlas", "=B3*2", None])
    sheet["E2"], sheet["F2"], sheet["E3"], sheet["F3"] = "Ville", "Code", "Lyon", "007"
    book.create_sheet("Secret").sheet_state = "hidden"
    buffer = io.BytesIO()
    book.save(buffer)
    out = xlsx_job(buffer.getvalue())
    texts = [p["text"] for p in out["passages"]]
    assert "Client : Rivage ; Montant : 4500 € ; Taux : 20 % (feuille « Ventes », tableau « Devis 2026 », ligne 3, cellules A3:C3)" in texts, texts
    assert any("Ville : Lyon ; Code : 007" in t and "E3:F3" in t for t in texts), texts
    assert any("formule sans résultat" in t for t in texts)
    assert "Secret" in out["warning"] and "B4" in out["warning"], out["warning"]
    print("tableaux : ok")


if __name__ == "__main__":
    selftest()
