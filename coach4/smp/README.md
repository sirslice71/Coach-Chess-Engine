# Coach 4 Lazy SMP

Build the playing binary with cargo build --manifest-path coach3/Cargo.toml
--release --locked --features coach4-nnue --bin coach2-uci. Select a net
with EvalFile. Threads defaults to 1 and accepts 1 through 64. Existing
data generation, tuning, bench and ordinary test settings stay single-threaded.

The main search decides time, score and best move, using the existing
interrupted-iteration and legal fallback rules. Helpers rotate root order
by ID and depth. They own cloned positions including NNUE stacks, their
own histories, evaluation caches and recursive searches. Only immutable
weights and the two search tables are shared. Each table has 1024 mutex
shards. A probe copies the full record under its shard lock. Moves are
validated against the board before ordering or playing. At one thread
the private tables use direct indexing.

The controller joins the whole team before reconfiguration. Ponder searches
warm the tables until ponderhit, when the normal timed search starts. Stop
returns the available result. SMP reports aggregate main-search nodes using
Coach's convention excluding leaf_nodes, with wall time including worker
startup and join. For exact go nodes budgets select one thread. At more
than one thread the node limit applies to the main search.

The optional pack waits for the shared history lock and three idle minutes.
It builds one executable with a verified snapshot of the selected plain 2048
net. It plays 3000 pairs at 8+0.1 with concurrency 2, writes the shared
ELO-HISTORY entry and never promotes.

    powershell.exe -NoProfile -ExecutionPolicy Bypass -File G:\coach4-smp\coach4\pack\run_smp.ps1
