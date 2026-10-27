import React from 'react';
import type SplitPanel from '@awesome.me/webawesome/dist/components/split-panel/split-panel.js';

/**
 * Width of the primary panel of a split panel, kept in localStorage. Controlled, otherwise the split
 * panel goes back to its initial width at each render.
 * @param storageKey localStorage key of the width in pixels
 * @param defaultWidth Width in pixels when none is saved
 * @returns The width, the `onWaReposition` handler and the `ref` of the split panel
 */
export const usePanelWidth = (
    storageKey: string,
    defaultWidth: number
): [number, (e: Event) => void, (element: HTMLElement | null) => void] => {
    const [width, setWidth] = React.useState(
        () => Number(localStorage.getItem(storageKey)) || defaultWidth
    );
    const onReposition = (e: Event) => {
        // Also receives the bubbling wa-reposition events of the popups and split panels inside the panels
        if (e.target !== e.currentTarget) {
            return;
        }
        const newWidth = Math.round((e.target as SplitPanel).positionInPixels);
        // NaN or 0 while a nested split panel has no size yet
        if (!(newWidth > 0)) {
            return;
        }
        setWidth(newWidth);
        localStorage.setItem(storageKey, String(newWidth));
    };
    // A split panel without size yet (nested in another one) reads its width from the attribute once
    // sized, but React only sets the property
    const ref = (element: HTMLElement | null) =>
        element?.setAttribute('position-in-pixels', String(width));
    return [width, onReposition, ref];
};
