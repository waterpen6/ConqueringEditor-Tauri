"""Rebuild the embedded APK verifier with the supported Android SDK library."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import tempfile
import zipfile

parser = argparse.ArgumentParser()
parser.add_argument('--java-home', type=Path, required=True)
parser.add_argument('--sdk', type=Path, required=True)
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
source = root / 'src-tauri/crates/remake-build/tools/apk-verifier'
sdk_jar = args.sdk / 'build-tools/30.0.2/lib/apksigner.jar'
expected_sdk_sha256 = '20f5a8a250403a96e87d89149a63dade1a8707014ee952704922a7769939be13'
if hashlib.sha256(sdk_jar.read_bytes()).hexdigest() != expected_sdk_sha256:
    raise SystemExit('Unvalidated apksigner library; use the documented SDK version')
with tempfile.TemporaryDirectory(prefix='conquering-apk-verifier-') as temporary:
    classes = Path(temporary)
    java_sources = sorted(source.rglob('*.java'))
    subprocess.run([str(args.java_home / 'bin/javac.exe'), '--release', '8', '-cp', str(sdk_jar), '-d', str(classes), *(str(path) for path in java_sources)], check=True)
    destination = source / 'verifier.jar'
    with zipfile.ZipFile(destination, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
        files = [(path.relative_to(classes).as_posix(), path) for path in classes.rglob('*.class')]
        files += [('META-INF/LICENSE', source / 'LICENSE'), ('META-INF/NOTICE', source / 'NOTICE')]
        for name, path in sorted(files):
            entry = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, path.read_bytes())
    receipt = {'sdkSha256': expected_sdk_sha256, 'jarSha256': hashlib.sha256(destination.read_bytes()).hexdigest(),
        'sources': {path.relative_to(source).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in java_sources}}
    (source / 'build.json').write_text(json.dumps(receipt, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(receipt, indent=2))
