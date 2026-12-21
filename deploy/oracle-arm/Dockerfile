FROM node:22-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --shell /bin/bash soor
USER soor
WORKDIR /home/soor/soor

COPY --chown=soor:soor scripts/soor-agy-mic-bridge.mjs scripts/soor-agy-pty.py scripts/soor-agy-editor.sh ./scripts/
RUN chmod 755 ./scripts/soor-agy-pty.py ./scripts/soor-agy-editor.sh

# Mount your authenticated `agy` binary and `~/.gemini` directory at runtime:
#   -v "$HOME/.local/bin/agy:/usr/local/bin/agy:ro"
#   -v "$HOME/.gemini:/home/soor/.gemini"
# Pass the relay URL via RELAY_URL env var.
ENV RELAY_URL=""
ENV MIC_PORT="24713"

CMD ["sh", "-c", "exec node scripts/soor-agy-mic-bridge.mjs --headless-agy --port \"$MIC_PORT\" --relay \"$RELAY_URL\""]
