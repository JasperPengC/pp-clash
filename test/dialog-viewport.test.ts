import { expect, it } from 'vitest';
import { dialogViewport } from '../src/core/dialog-viewport';

it('默认使用整个可视区域', () => {
  expect(dialogViewport({ width: 390, height: 844 })).toEqual({ left: 0, top: 0, width: 390, height: 844, keyboard: false });
});

it('使用移动浏览器缩放及滚动后的视觉视口', () => {
  expect(dialogViewport({ width: 390, height: 844, visual: { left: 12, top: 40, width: 320, height: 460 } }))
    .toEqual({ left: 12, top: 40, width: 320, height: 460, keyboard: false });
});

it('Android adjustNothing 下用原生键盘边界缩小可用区域', () => {
  expect(dialogViewport({ width: 390, height: 844, ime: 320 }).height).toBe(524);
});

it('视觉视口已经避开键盘时不重复扣除键盘高度', () => {
  expect(dialogViewport({ width: 390, height: 844, ime: 320, visual: { left: 0, top: 0, width: 390, height: 524 } }).height).toBe(524);
});

it('键盘存在时横屏按新的窗口尺寸重新计算', () => {
  expect(dialogViewport({ width: 844, height: 390, ime: 180 })).toEqual({ left: 0, top: 0, width: 844, height: 210, keyboard: true });
});

it('忽略无效键盘尺寸，并把偏移和尺寸限制在窗口内', () => {
  expect(dialogViewport({ width: 390, height: 844, ime: NaN, visual: { left: -10, top: 30, width: 500, height: 900 } }))
    .toEqual({ left: 0, top: 30, width: 390, height: 814, keyboard: false });
});
