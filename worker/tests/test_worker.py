import json
import os
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import brain
import processor
import service
import store


class FakeBrain:
    def read_image(self, path):
        return 'Read page from fake Paddle backend'

    def classify(self, text):
        return 'invoice', 'Invoice summary'


class WorkerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.old_root = store.ROOT
        store.ROOT = Path(self.temp.name)
        store.setup()

    def tearDown(self):
        store.ROOT = self.old_root
        self.temp.cleanup()

    def job(self, text=b'facture de test'):
        return store.enqueue('invoice.txt', text)

    def test_pause_stop_and_resume_keep_completed_checkpoints(self):
        job_id = self.job(b'A' * 20001)
        job = store.claim()
        entered, release = threading.Event(), threading.Event()
        actual = processor.read_unit
        def slow(path, unit, brain, scratch):
            entered.set()
            self.assertTrue(release.wait(3))
            return actual(path, unit, brain, scratch)
        with mock.patch.object(processor, 'read_unit', side_effect=slow):
            thread = threading.Thread(target=service.run_job, args=(job, FakeBrain()))
            thread.start()
            self.assertTrue(entered.wait(3))
            store.control(job_id, 'pause')
            self.assertEqual(store.snapshot()[0]['status'], 'pausing')
            release.set()
            thread.join(3)
            self.assertFalse(thread.is_alive())
        paused = store.snapshot()[0]
        self.assertEqual((paused['status'], paused['done'], paused['total']), ('paused', 1, 3))
        store.control(job_id, 'resume')
        service.run_job(store.claim(), FakeBrain())
        completed = store.snapshot()[0]
        self.assertEqual((completed['status'], completed['done'], completed['total']), ('completed', 3, 3))
        self.assertEqual(completed['category'], 'invoice')
        with store.db() as con:
            self.assertEqual(con.execute('SELECT COUNT(*) FROM units').fetchone()[0], 2)
        store.delete(job_id)
        self.assertEqual(store.snapshot(), [])
        self.assertEqual(list(store.ROOT.glob('*.txt')), [])

    def test_stop_and_recovery_from_interrupted_worker(self):
        job_id = self.job()
        store.claim()
        store.control(job_id, 'stop')
        store.recover()
        self.assertEqual(store.snapshot()[0]['status'], 'stopped')
        store.control(job_id, 'resume')
        store.claim()
        store.recover()
        self.assertEqual(store.snapshot()[0]['status'], 'queued')
        service.run_job(store.claim(), FakeBrain())
        self.assertEqual(store.snapshot()[0]['status'], 'completed')

    def test_failed_classifier_preserves_text_and_can_resume(self):
        job_id = self.job()
        class Broken(FakeBrain):
            def classify(self, text):
                raise brain.BrainError('Model unavailable.')
        service.run_job(store.claim(), Broken())
        job = store.snapshot()[0]
        self.assertEqual(job['status'], 'failed')
        self.assertIn('facture de test', job['preview'])
        self.assertIn('Model unavailable.', job['logs'][0]['message'])
        store.control(job_id, 'resume')
        service.run_job(store.claim(), FakeBrain())
        self.assertEqual(store.snapshot()[0]['status'], 'completed')

    def test_filenames_validation_and_single_owner(self):
        for name, data in [('../evil.txt', b'test'), ('bad.pdf', b'not a PDF'), ('x.xlsx', b'bad')]:
            with self.assertRaises(ValueError):
                store.enqueue(name, data)
        lock = service.lock_worker()
        try:
            with self.assertRaises(RuntimeError):
                service.lock_worker()
        finally:
            lock.close()

    def test_pdf_and_xlsx_real_parsers_with_mock_model(self):
        try:
            import pymupdf as fitz
            import openpyxl
        except ImportError:
            self.skipTest('optional PyMuPDF and openpyxl not installed')
        pdf = store.ROOT / 'document.pdf'
        doc = fitz.open()
        page = doc.new_page()
        page.insert_text((72, 72), 'Invoice 123')
        doc.save(pdf)
        doc.close()
        parts = processor.units(pdf, 'document.pdf')
        self.assertEqual(len(parts), 1)
        with tempfile.TemporaryDirectory() as scratch:
            self.assertEqual(processor.read_unit(pdf, parts[0], FakeBrain(), scratch), 'Read page from fake Paddle backend')
        xlsx = store.ROOT / 'workbook.xlsx'
        book = openpyxl.Workbook()
        book.active.title = 'Invoices'
        book.active.append(['Supplier', 'Total'])
        book.active.append(['Demo', 30])
        book.save(xlsx)
        parts = processor.units(xlsx, 'workbook.xlsx')
        self.assertEqual(parts[0][0], 'Sheet: Invoices')
        with tempfile.TemporaryDirectory() as scratch:
            self.assertIn('Supplier,Total', processor.read_unit(xlsx, parts[0], FakeBrain(), scratch))

    def test_paddle_adapter_uses_document_model_and_reuses_it(self):
        import types
        calls = []
        class Result:
            markdown = {'markdown_texts': 'Document **text**'}
        class Pipeline:
            def __init__(self, **kwargs):
                calls.append(kwargs)
            def predict(self, path):
                return [Result()]
        with mock.patch.dict(sys.modules, {'paddleocr': types.SimpleNamespace(PaddleOCRVL=Pipeline)}):
            reader = brain.DocumentBrain()
            self.assertEqual(reader.read_image('page.png'), 'Document **text**')
            self.assertEqual(reader.read_image('page2.png'), 'Document **text**')
            self.assertEqual(len(calls), 1)
            self.assertEqual(calls[0]['pipeline_version'], 'v1.5')

    def test_groq_classification_only_when_explicit(self):
        class Response:
            def __enter__(self): return self
            def __exit__(self, *args): pass
            def read(self, size): return json.dumps({'choices': [{'message': {'content': json.dumps({'category': 'invoice', 'summary': 'A demo invoice'})}}]}).encode()
        class Opener:
            def open(self, req, timeout):
                self.assert_request(req)
                return Response()
            def assert_request(self, req):
                assert req.full_url == 'https://api.groq.com/openai/v1/chat/completions'
                assert req.get_header('Authorization') == 'Bearer test-key'
                assert 'secret document' in json.loads(req.data)['messages'][1]['content']
        with mock.patch.dict(os.environ, {'WORKER_CLASSIFIER': 'groq', 'GROQ_API_KEY': 'test-key'}), mock.patch('urllib.request.build_opener', return_value=Opener()):
            self.assertEqual(brain.DocumentBrain().classify('secret document'), ('invoice', 'A demo invoice'))


if __name__ == '__main__':
    unittest.main()
