#!/bin/sh
# Synthetic protocols only. No CLI lookup, shell evaluation or network calls.
set -eu
case "${0##*/}" in
  codex) kind=codex ;;
  claude) kind=claude ;;
  *) exit 91 ;;
esac
case "$kind:$*" in
  "codex:--version") echo "codex-cli 0.0.0-branchraft"; exit ;;
  "claude:--version") echo "0.0.0-branchraft (Claude Code)"; exit ;;
  "codex:--help") echo "Commands: exec resume"; exit ;;
  "codex:exec --help") echo "resume --json --sandbox workspace-write -"; exit ;;
  "codex:exec resume --help") echo "SESSION_ID -"; exit ;;
  "claude:--help") echo "-p --print --output-format stream-json --verbose --resume"; exit ;;
  "codex:"|"claude:") echo "Interactive fixture"; exit ;;
  "codex:exec --json --sandbox workspace-write -") ;;
  "codex:exec --json --sandbox workspace-write resume thread_1 -") ;;
  "claude:-p --output-format stream-json --verbose") ;;
  "claude:-p --output-format stream-json --verbose --resume session_1") ;;
  *) exit 92 ;;
esac
[ -z "${OPENAI_API_KEY-}${ANTHROPIC_API_KEY-}${BRANCHRAFT_GRANT-}${CLAUDE_CODE_OAUTH_TOKEN-}" ] || exit 93
IFS= read -r scenario || exit 94
if [ "$kind" = codex ]; then
  printf '%s' '{"type":"thread.'
  /bin/sleep 0.01
  echo 'started","thread_id":"thread_1"}'
  echo '{"type":"turn.started"}'
  echo '{"type":"item.completed","item":{"type":"agent_message","id":"msg_1","text":"private fixture text"}}'
  final='{"type":"turn.completed","id":"turn_1","usage":{"input_tokens":50,"cached_input_tokens":12,"output_tokens":15,"reasoning_output_tokens":5}}'
else
  printf '%s' '{"type":"system","sub'
  /bin/sleep 0.01
  echo 'type":"init","session_id":"session_1"}'
  echo '{"type":"assistant","message":{"id":"msg_1","content":[{"type":"text","text":"private fixture text"}],"usage":{"input_tokens":5,"output_tokens":2}}}'
  final='{"type":"result","subtype":"success","is_error":false,"uuid":"resp_1","session_id":"session_1","usage":{"input_tokens":10,"cache_read_input_tokens":4,"cache_creation_input_tokens":3,"output_tokens":6},"total_cost_usd":0.012345}'
fi
case "$scenario" in
  # Both profiles accept the approved task briefing over stdin.
  '{"run":'*'"name":"shipping.threshold"'*'"content":"After coupons in cents."'*) echo "$final" ;;
  ok) echo "$final" ;;
  duplicate) echo "$final"; echo "$final" ;;
  mismatch) echo "$final"; echo '{"type":"turn.completed","id":"turn_1","usage":{"input_tokens":11,"output_tokens":1}}' ;;
  malformed) echo '{"type":INVALID}'; echo "$final" ;;
  partial) printf '%s' "$final" ;;
  missing) exit 0 ;;
  interrupted) echo '{"type":"assistant","message":{"id":"msg_1","usage":{"input_tokens":5,"output_tokens":4}}}'; exec /bin/sleep 60 ;;
  nonzero) echo "$final"; exit 7 ;;
  wait) echo 'private diagnostic' >&2; exec /bin/sleep 60 ;;
  codex_error) echo '{"type":"turn.failed","error":{"message":"synthetic"}}' ;;
  permission) echo '{"type":"result","subtype":"success","is_error":false,"permission_denials":[{"tool_name":"fixture"}]}' ;;
  error) echo '{"type":"result","subtype":"error_during_execution","is_error":true,"uuid":"error_1","usage":{"input_tokens":5,"output_tokens":3}}' ;;
  quota) echo '{"type":"error","code":"usage_limit_reached","message":"private diagnostic"}'; exit 1 ;;
  auth) echo '{"type":"error","code":"authentication_failed"}' ;;
  resumed) echo '{"type":"result","subtype":"success","is_error":false,"uuid":"resp_2","session_id":"session_1","usage":{"input_tokens":16,"cache_read_input_tokens":5,"cache_creation_input_tokens":4,"output_tokens":9},"total_cost_usd":0.020001}' ;;
  *) exit 95 ;;
esac
