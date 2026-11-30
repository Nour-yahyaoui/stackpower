"""Document mission. Each unit is independently checkpointed by the queue."""
import csv
import io
import zipfile
from pathlib import Path

from brain import BrainError

MAX_UNITS = 100
MAX_TEXT_PER_UNIT = 100_000


def units(path, filename):
    ext = Path(filename).suffix.lower()
    if ext in ('.txt', '.md', '.csv'):
        try:
            text = Path(path).read_text(encoding='utf-8-sig')
        except UnicodeError as exc:
            raise BrainError('Text files must be UTF-8.') from exc
        if not text.strip():
            raise BrainError('The file is empty.')
        parts = [text[i:i + 20000] for i in range(0, len(text), 20000)]
        if len(parts) > MAX_UNITS:
            raise BrainError('Document exceeds the 100-unit limit.')
        return [('Text part %d' % (i + 1), 'text', p) for i, p in enumerate(parts)]
    if ext == '.xlsx':
        try:
            import openpyxl
            with zipfile.ZipFile(path) as archive:
                if sum(i.file_size for i in archive.infolist()) > 50_000_000 or len(archive.infolist()) > 2000:
                    raise BrainError('Spreadsheet exceeds the expanded size limit.')
            book = openpyxl.load_workbook(path, read_only=True, data_only=True, keep_links=False)
            if len(book.sheetnames) > MAX_UNITS:
                book.close()
                raise BrainError('Spreadsheet exceeds the 100-sheet limit.')
            try:
                return [('Sheet: ' + name[:100], 'xlsx', name) for name in book.sheetnames]
            finally:
                book.close()
        except ImportError as exc:
            raise BrainError('openpyxl is not installed. See worker setup in the README.') from exc
        except BrainError:
            raise
        except Exception as exc:
            raise BrainError('Unable to read spreadsheet; check its format and size.') from exc
    if ext == '.pdf':
        try:
            import pymupdf as fitz
            with fitz.open(path) as doc:
                if doc.needs_pass:
                    raise BrainError('Password-protected PDFs are not supported.')
                if not 1 <= len(doc) <= MAX_UNITS:
                    raise BrainError('PDF must have between 1 and 100 pages.')
                return [('Page %d' % (i + 1), 'pdf', i) for i in range(len(doc))]
        except ImportError as exc:
            raise BrainError('PyMuPDF is not installed. See worker setup in the README.') from exc
        except BrainError:
            raise
        except Exception as exc:
            raise BrainError('Unable to read PDF; check its format.') from exc
    if ext in ('.png', '.jpg', '.jpeg'):
        try:
            from PIL import Image
            with Image.open(path) as image:
                if image.width * image.height > 20_000_000:
                    raise BrainError('Image exceeds the 20 megapixel limit.')
                image.verify()
        except ImportError as exc:
            raise BrainError('Pillow is not installed. See worker setup in the README.') from exc
        except BrainError:
            raise
        except Exception as exc:
            raise BrainError('Unable to read image; check its format and size.') from exc
        return [('Image', 'image', None)]
    raise BrainError('Unsupported file type.')


def read_unit(path, unit, brain, scratch):
    label, kind, value = unit
    if kind == 'text':
        return value
    if kind == 'xlsx':
        import openpyxl
        book = openpyxl.load_workbook(path, read_only=True, data_only=True, keep_links=False)
        try:
            sheet = book[value]
            if (sheet.max_column or 0) > 100 or (sheet.max_row or 0) > 1000:
                raise BrainError('Spreadsheet exceeds 1,000 rows or 100 columns per sheet.')
            output = io.StringIO()
            writer = csv.writer(output)
            for i, row in enumerate(sheet.iter_rows(values_only=True)):
                if i >= 1000 or len(row) > 100:
                    raise BrainError('Spreadsheet exceeds 1,000 rows or 100 columns per sheet.')
                writer.writerow([str(x)[:1000] if x is not None else '' for x in row])
                if output.tell() > MAX_TEXT_PER_UNIT:
                    raise BrainError('Spreadsheet sheet exceeds the extracted text limit.')
            return output.getvalue()
        finally:
            book.close()
    if kind == 'image':
        return brain.read_image(path)
    if kind == 'pdf':
        import pymupdf as fitz
        with fitz.open(path) as doc:
            page = doc.load_page(value)
            # Bound page dimensions before allocating the rendered image.
            if page.rect.width > 3000 or page.rect.height > 3000:
                raise BrainError('PDF page dimensions exceed the safety limit.')
            img = page.get_pixmap(matrix=fitz.Matrix(1.5, 1.5), alpha=False)
            image_path = Path(scratch) / 'page.png'
            img.save(str(image_path))
            return brain.read_image(image_path)
    raise BrainError('Unsupported document unit.')
