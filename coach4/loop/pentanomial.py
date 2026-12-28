"""Fastchess normalized SPRT, elo0=0, elo1=10, alpha=beta=.05.

See Disservin/fastchess app/src/matchmaking/sprt/sprt.cpp (getLLR_normalized)
and elo/elo_pentanomial.cpp. Alpha and beta set stopping bounds only.
"""
import math

SCORES = (0., .25, .5, .75, 1.)


def counts(config, candidate, baseline, games):
    stats = config["stats"]
    if set(stats) != {f"new-{candidate[:8]} vs best-{baseline[:8]}"}:
        raise ValueError("Wrong fastchess pairing")
    row = next(iter(stats.values()))
    values = [row["penta_" + k] for k in ("LL", "LD", "WL", "DD", "WD", "WW")]
    if any(type(n) is not int or n < 0 for n in values) or 2*sum(values) != games:
        raise ValueError("Incomplete or invalid saved pairs")
    ll, ld, wl, dd, wd, ww = values
    return [ll, ld, wl + dd, wd, ww]


def theta(phi, probs):
    # Interpolate, truncate, project with fastchess's reversed endpoints.
    a, b = -1/min(phi), -1/max(phi)
    fa, fb = -math.inf, math.inf
    eps = 1e-7
    budget = math.ceil(math.log2(abs(b-a)/(2*eps))) + .99
    while abs(b-a) > 2*eps:
        mid = (a+b)/2
        radius = eps*2**budget - (b-a)/2
        budget -= 1
        delta = .1*(b-a)**2
        x = (fb*a-fa*b)/(fb-fa)
        sign = math.copysign(1, mid-x)
        x = x + sign*delta if delta <= abs(mid-x) else mid
        if abs(x-mid) > radius:
            x = mid - sign*radius
        fx = sum(p*v/(1+x*v) for p, v in zip(probs, phi))
        if fx == 0:
            return x
        if fx < 0:
            a, fa = x, fx
        else:
            b, fb = x, fx
    return (a+b)/2


def moments(prob):
    mu = sum(x*p for x, p in zip(SCORES, prob))
    return mu, sum(p*(x-mu)**2 for x, p in zip(SCORES, prob))


def mle(probs, elo):
    t = math.sqrt(2)*elo/(800/math.log(10))
    p = [.2]*5
    for _ in range(10):
        mu, variance = moments(p)
        sigma = math.sqrt(variance)
        phi = [x-.5-.5*t*sigma*(1+((x-mu)/sigma)**2) for x in SCORES]
        root = theta(phi, probs)
        new = [q/(1+root*v) for q, v in zip(probs, phi)]
        change = max(abs(i-j) for i, j in zip(new, p))
        p = new
        if change < 1e-4:
            break
    return p


def evaluate(bins):
    weights = [n or .001 for n in bins]
    n = sum(weights)
    probs = [w/n for w in weights]
    llr = n*sum(q*(math.log(b)-math.log(a))
                for q, a, b in zip(probs, mle(probs, 0), mle(probs, 10)))
    pairs = sum(bins)
    score, variance = moments([x/pairs for x in bins])
    width = 1.959963984540054*math.sqrt(variance/pairs)

    def elo(p):
        return 400*math.log10(p/(1-p)) if 0 < p < 1 else None

    lo, hi = elo(score-width), elo(score+width)
    error = (hi-lo)/2 if None not in (lo, hi) else None
    return dict(pentanomial=bins, games=2*pairs, llr=llr, elo=elo(score), error=error)


def combine(first, second):
    if first["games"] != 4000 or second["games"] != 4000 or first["srand"] == second["srand"]:
        raise ValueError("Expected two independent 4000-game matches")
    return evaluate([a+b for a, b in zip(first["pentanomial"], second["pentanomial"])])
