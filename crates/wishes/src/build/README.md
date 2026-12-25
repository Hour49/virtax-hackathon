# The builder

Makes a checked version from a sentence. `mod.rs` is the only door in, and `steps.rs` has the plan of a wish.

## Known limits

**Silence.** Each check runs twice with the change. If the machine of the version is gone in one of these runs, the run is
done again, up to two times, because that can be our own trouble. So a version that ends its machine now and then can still
count as checked. A page that hangs is something else: a failed step for the check runner, so the check fails.

**A refused check.** A check can type a title and then follow a link with it. If the page has a list, a box or radio buttons where the check
types, the runner refuses the check (`NotTyped`). In a run with the change, that uses up the try, because other code can
build a text field. A list of the app's own that the check reaches only with the change looks the same. No other code helps
there, so all three tries are spent before the owner reads why.
