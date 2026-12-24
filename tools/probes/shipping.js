// This function only receives closed, built-in modules and numeric sample data.
// It never reads a worktree, imports dependencies, automates apps or evaluates input.
function observe(points) {
    return points.map(function (pair) {
        const subtotal = pair[0], coupon = pair[1];
        const a = typeof cart === "function" ? cart(subtotal, coupon) : null;
        const b = typeof quote === "function" ? quote({ subtotal, coupon }) : null;
        if (a !== null && typeof a.unlocked !== "boolean") throw Error("invalid cart");
        if (b !== null && (!Number.isSafeInteger(b.shippingCents) || b.shippingCents < 0)) {
            throw Error("invalid quote");
        }
        return [a === null ? null : a.unlocked, b === null ? null : b.shippingCents];
    });
}
