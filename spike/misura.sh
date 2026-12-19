#!/bin/zsh
# misura.sh <pid custode> [pid finestra]
# Memoria e processore di custode, finestra e sessioni Claude aperte dal custode:
# il processo `claude` e i suoi server MCP (tutti i discendenti) contati a parte.
zmodload zsh/mathfunc 2>/dev/null
C=$1; F=$2
mb() { footprint $1 2>/dev/null | awk '/phys_footprint:/ {v=$2; u=$3; if (u=="KB") v/=1024; if (u=="GB") v*=1024; printf "%.0f", v; exit}' }
discendenti() { for c in $(pgrep -P $1); do echo $c; discendenti $c; done }
print "custode: $(mb $C) MB, cpu $(ps -o %cpu= -p $C | tr -d ' ')%"
[[ -n "$F" ]] && print "finestra: $(mb $F) MB, cpu $(ps -o %cpu= -p $F | tr -d ' ')%"
n=0; tc=0; tm=0; pc=0; pm=0; nm=0
for s in $(pgrep -P $C); do
  for cl in $s $(pgrep -P $s -x claude 2>/dev/null; pgrep -P $s claude 2>/dev/null | sort -u); do
    [[ "$(ps -o comm= -p $cl)" == *claude* ]] || continue
    n=$((n+1))
    tc=$(( tc + $(mb $cl) )); pc=$(( pc + $(ps -o %cpu= -p $cl | tr -d ' ') ))
    figli=($(discendenti $cl))
    nm=$(( nm + ${#figli} ))
    if (( ${#figli} )); then
      tm=$(( tm + $(ps -o rss= -p ${(j:,:)figli} | awk '{s+=$1} END {printf "%.0f", s/1024}') ))
      pm=$(( pm + $(ps -o %cpu= -p ${(j:,:)figli} | awk '{s+=$1} END {printf "%.1f", s}') ))
    fi
    break
  done
done
print "sessioni claude: $n"
(( n )) && print "  claude: totale $tc MB (media $(( tc / n )) MB), cpu ${pc}%"
(( n )) && print "  server MCP e altri figli: $nm processi, rss totale $tm MB (media $(( tm / n )) MB), cpu ${pm}%"
print "memoria: $(memory_pressure | tail -1)"
print "swap: $(sysctl -n vm.swapusage)"
