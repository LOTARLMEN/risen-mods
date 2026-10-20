"""Constant getter parsing must fail closed; native bytes are checked separately with --check."""
from pathlib import Path
import runpy
import unittest

constant = runpy.run_path(str(Path(__file__).with_name('generate-property-set-types.py')))['constant']


class GetterTest(unittest.TestCase):
    def test_dword_return_not_byte_return(self):
        self.assertEqual(constant(bytes.fromhex('b835120000c3cccc')), (0x1235, bytes.fromhex('b835120000c3')))
        self.assertIsNone(constant(bytes.fromhex('b035c3')))

    def test_both_zero_encodings(self):
        for data in ('33c0c3', '31c0c3'):
            self.assertEqual(constant(bytes.fromhex(data)), (0, bytes.fromhex(data)))

    def test_truncation_and_nonconstant_code(self):
        data = bytes.fromhex('b835120000c3')
        for n in range(len(data)):
            self.assertIsNone(constant(data[:n]))
        for code in ('488b01c3', '33c0ffc0c3', 'b83512000090c3', 'e900000000', '32c0c3'):
            self.assertIsNone(constant(bytes.fromhex(code)))


if __name__ == '__main__':
    unittest.main()
