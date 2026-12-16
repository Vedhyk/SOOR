#!/bin/bash
# Local compatibility build for Command Line Tools 15.5. Make a private copy
# of the Metal bridge. Do not change Cargo's shared dependency cache.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fetch --locked --target "$(rustc -vV | awk '/host:/{print $2}')"
work="$PWD/target/sdk15"
mkdir -p "$work/bin"
export SOOR_METAL="$work/metal"
bridge=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/apple-metal-0.10.0/swift-bridge)
mkdir -p "$SOOR_METAL"
cp -R "${bridge[0]}/." "$SOOR_METAL"
python3 - <<'PY'
from pathlib import Path
import os
root=Path(os.environ['SOOR_METAL'])/'Sources/AppleMetalBridge'
p=root/'State.swift'
p.write_text(''.join(l for l in p.read_text().splitlines(True) if 'descriptor.reductionMode =' not in l and 'descriptor.lodBias =' not in l))
p=root/'Exhaustive.swift'
s=p.read_text()
i=s.index('    guard #available',s.index('public func ametal_device_new_tensor('))
p.write_text(s[:i]+'    am_store_error_message(outErrorMessage, "Tensor support needs SDK 26")\n    return nil'+s[s.index('\n}',i):])
PY
cat > "$work/bin/swift" <<'WRAP'
#!/bin/bash
args=("$@")
if [[ "$PWD" == */apple-metal-0.10.0 ]]; then
  for i in "${!args[@]}"; do
    if [[ "${args[i]}" == swift-bridge ]]; then args[i]="$SOOR_METAL"; fi
  done
fi
exec /usr/bin/swift "${args[@]}"
WRAP
chmod +x "$work/bin/swift"
export PATH="$work/bin:$PATH"
export SOOR_SDK15=1
export HEX_LOCAL_BUILD=1
if [[ $# == 0 ]]; then set -- cargo build --locked --bin soor; fi
exec "$@"
