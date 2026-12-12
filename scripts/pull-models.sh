#!/usr/bin/env bash
# Pull Ollama models through Ollama's HTTP API, so it works on the machine
# running Ollama or from another one pointed at it. Needs only curl, and runs
# under the bash that ships with macOS.
#
#   scripts/pull-models.sh                        $PULL_MODELS, or the defaults below
#   scripts/pull-models.sh qwen3:8b gemma3:4b     these models
#   OLLAMA_HOST=http://macmini.local:11434 scripts/pull-models.sh
#   ENV_FILE=~/ollama.env scripts/pull-models.sh  read OLLAMA_HOST and PULL_MODELS from a file
#
# Pulling a model that's already up to date only checks it, so this is also
# how to update them. Exits non-zero if any model failed.
set -euo pipefail

DEFAULT_MODELS="hermes3:8b gemma3:4b"

if [[ -n "${ENV_FILE:-}" ]]; then
  set -a
  # shellcheck source=/dev/null
  source "$ENV_FILE"
  set +a
fi

# OLLAMA_HOST may be a bind address (0.0.0.0) meant for `ollama serve`;
# connect to this machine in that case, as Sagaloom does.
host=${OLLAMA_HOST:-127.0.0.1:11434}
scheme=http
[[ $host == https://* ]] && scheme=https
host=${host#*://}
host=${host%%/*}
port=11434
if [[ $host =~ ^(.*):([0-9]+)$ ]]; then
  host=${BASH_REMATCH[1]}
  port=${BASH_REMATCH[2]}
fi
case $host in "" | 0.0.0.0 | localhost | "::" | "[::]") host=127.0.0.1 ;; esac
base="$scheme://$host:$port"

if [[ $# -gt 0 ]]; then
  models=("$@")
else
  # shellcheck disable=SC2206 # split the list on spaces
  models=(${PULL_MODELS:-$DEFAULT_MODELS})
fi

if ! curl -sf --max-time 5 "$base/api/tags" >/dev/null; then
  echo "Couldn't reach Ollama at $base. Is it running, and listening beyond localhost if it's on another machine?" >&2
  exit 1
fi
echo "Pulling ${#models[@]} model(s) from Ollama at $base"

# Follow one pull's progress lines. It succeeds only on Ollama's "success";
# an error line, or a stream that ends without one, is a failure.
pull() {
  local model=$1 line status last="" total completed
  # No -f: an HTTP error's body is where Ollama says what went wrong.
  curl -sN -X POST "$base/api/pull" -H 'content-type: application/json' -d "{\"model\":\"$model\"}" |
    {
      # `|| -n $line`: the last line may come without a newline.
      while IFS= read -r line || [[ -n $line ]]; do
        if [[ $line =~ \"error\":\"([^\"]*)\" ]]; then
          [[ -t 1 ]] && printf '\n'
          echo "  $model: ${BASH_REMATCH[1]}" >&2
          exit 1
        fi
        [[ $line =~ \"status\":\"([^\"]*)\" ]] || continue
        status=${BASH_REMATCH[1]}
        total=0 completed=0
        [[ $line =~ \"total\":([0-9]+) ]] && total=${BASH_REMATCH[1]}
        [[ $line =~ \"completed\":([0-9]+) ]] && completed=${BASH_REMATCH[1]}
        if [[ -t 1 ]]; then
          if ((total > 0)); then
            printf '\r\033[K  %s: %s %d%%' "$model" "$status" $((completed * 100 / total))
          else
            printf '\r\033[K  %s: %s' "$model" "$status"
          fi
        elif [[ $status != "$last" ]]; then
          echo "  $model: $status"
        fi
        last=$status
        [[ $status == success ]] && { [[ -t 1 ]] && printf '\n'; exit 0; }
      done
      [[ -t 1 ]] && printf '\n'
      echo "  $model: the pull stopped before it finished" >&2
      exit 1
    }
}

failed=()
for m in "${models[@]}"; do
  pull "$m" || failed+=("$m")
done

if ((${#failed[@]})); then
  echo "Failed: ${failed[*]}" >&2
  exit 1
fi
echo "Done."
