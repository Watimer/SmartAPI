import json
import os
import pathlib
import sys
import types

snapshot = pathlib.Path(sys.argv[1])
sys.path.insert(0, sys.argv[3])
package = types.ModuleType('ccl_chromium_reader')
package.__path__ = [str(pathlib.Path(sys.argv[2]) / 'ccl_chromium_reader')]
sys.modules[package.__name__] = package
from ccl_chromium_reader import ccl_chromium_indexeddb

root = snapshot / 'source' / 'IndexedDB'
wrapper = ccl_chromium_indexeddb.WrappedIndexDB(root / 'file__0.indexeddb.leveldb', root / 'file__0.indexeddb.blob')
latest = {}
for record in wrapper._raw_db._fetched_records:
    previous = latest.get(record.key)
    if previous is None or previous.seq < record.seq:
        latest[record.key] = record
wrapper._raw_db._fetched_records = list(latest.values())
data = {}
for name in ['ApiDetail', 'HttpFolders', 'ProjectSetting', 'CommonParameters', 'Environments', 'RequestHistory']:
    rows = list(wrapper['AppDatabase'][name].iterate_records())
    data[name] = [row.value for row in rows if row.is_live and row.value is not None]
    print(name, len(data[name]))
destination = snapshot / 'decoded.json'
def encode_special(value):
    if type(value).__name__ == '_Undefined':
        return None
    raise TypeError(type(value).__name__)

encoded = json.dumps(data, ensure_ascii=False, default=encode_special)
with open(os.open(destination, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), 'w') as output:
    output.write(encoded)
