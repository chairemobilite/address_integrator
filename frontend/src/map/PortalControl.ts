import type { IControl } from 'maplibre-gl';

/** MapLibre IControl that only owns the container node; React renders the control into it through a portal */
export class PortalControl implements IControl {
    readonly container = document.createElement('div');

    /**
     * @param className CSS class of the container, added to the MapLibre control class
     */
    constructor(private readonly className: string) {}

    onAdd(): HTMLElement {
        this.container.className = `maplibregl-ctrl ${this.className}`;
        return this.container;
    }

    onRemove(): void {
        this.container.remove();
    }
}
