export function cart(subtotal = 0, coupon = 0) {
    return { unlocked: subtotal >= 10000 };
}
