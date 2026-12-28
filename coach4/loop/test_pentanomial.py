from pentanomial import evaluate, combine, counts

# Finished Coach loop match config.json and match.log, cycles 1-3.
for bins, llr, elo, error in [
        ([114,481,739,517,149], 2.61, 9.21, 7.70),
        ([155,461,784,436,164], -1.93, -.61, 7.94),
        ([102,342,484,315,92], -2.95, -6.12, 9.65)]:
    result = evaluate(bins)
    print(result)
    for key, expected in zip(("llr","elo","error"), (llr,elo,error)):
        assert round(result[key],2) == expected, (key, expected, result)

assert round(evaluate([55,232,361,236,65])["llr"],2) == .19
first = dict(evaluate([114,481,739,517,149]), srand=1)
replay = dict(evaluate([143,480,763,487,127]), srand=2)
both = combine(first, replay)
print("Cycle 1 with replay", both)
assert both["llr"] < 1 and both["pentanomial"] == [257,961,1502,1004,276]
assert combine(first, dict(first, srand=3))["llr"] >= 1
try:
    combine(first, first)
    raise AssertionError("same seed accepted")
except ValueError:
    pass
