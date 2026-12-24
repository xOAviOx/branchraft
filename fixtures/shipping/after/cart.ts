export function cart(subtotal = 0, coupon = 0) {
    return { unlocked: subtotal - coupon >= 10000 };
}
