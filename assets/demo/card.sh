#!/usr/bin/env bash
# Draws a centered title card between demo scenes.
# Usage: card.sh <kicker> <title> [subtitle] [key|key|...]
kicker=$1 title=$2 subtitle=${3:-} keys=${4:-}

cols=$(tput cols)
lines=$(tput lines)

mauve=$'\e[38;2;203;166;247m'
pink=$'\e[38;2;245;194;231m'
text=$'\e[38;2;205;214;244m'
sub=$'\e[38;2;166;173;200m'
badge=$'\e[48;2;203;166;247m\e[38;2;30;30;46m'
keycap=$'\e[48;2;49;50;68m\e[38;2;249;226;175m'
bold=$'\e[1m'
reset=$'\e[0m'

center() {
  local visible=$1 styled=$2
  printf '%*s%s\n' $(((cols - ${#visible}) / 2)) '' "$styled"
}

spaced() {
  local s=$1 out='' i
  for ((i = 0; i < ${#s}; i++)); do out+="${s:i:1} "; done
  printf '%s' "${out% }"
}

printf '\e[2J\e[H\e[?25l'
height=7
[[ -n $keys ]] && height=9
for ((i = 0; i < (lines - height) / 2; i++)); do echo; done

center " $kicker " "$badge$bold $kicker $reset"
echo
big=$(spaced "$title")
center "$big" "$bold$mauve$big$reset"
echo
center "$subtitle" "$text$subtitle$reset"
if [[ -n $keys ]]; then
  echo
  plain='' styled=''
  IFS='|' read -ra caps <<<"$keys"
  for k in "${caps[@]}"; do
    plain+=" $k   "
    styled+="$keycap$bold $k $reset   "
  done
  center "${plain%   }" "${styled%   }"
fi
echo
rule=$(printf '%*s' 24 '' | tr ' ' '-')
center "$rule" "$pink${rule//-/─}$reset"
