export function quote(order = { subtotal: 0, coupon: 0 }) {
    return { shippingCents: order.subtotal - order.coupon >= 10000 ? 0 : 800 };
}
