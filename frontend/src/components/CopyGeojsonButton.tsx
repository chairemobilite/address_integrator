import React, { JSX } from 'react';
import type { FeatureCollection } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

/** GeoJSON to copy and the message shown after the copy, see `CopyGeojsonButton` */
export type GeojsonToCopy = { geojson: FeatureCollection; message: string };

/**
 * Button copying in the clipboard a GeoJSON built from the addresses of the map view, e.g. the addresses to add in OSM
 * as nodes (see `osmNodesToAdd`) or the tags to add to OSM addresses (see `osmTagCorrections`), to paste in iD (the
 * fork of the Chaire Mobilité adds the nodes and tags); a message is shown after the copy
 * @param props.addresses Addresses of the map view of the municipality, none below the minimum zoom
 * @param props.label Text of the button
 * @param props.title Tooltip of the button
 * @param props.build Builds the GeoJSON to copy and the message from the addresses
 * @param props.onError Called with the message of a failed copy
 */
const CopyGeojsonButton = ({
    addresses,
    label,
    title,
    build,
    onError,
}: {
    addresses?: FeatureCollection;
    label: string;
    title: string;
    build: (addresses: FeatureCollection) => GeojsonToCopy;
    onError: (message: string) => void;
}): JSX.Element => {
    const [copied, setCopied] = React.useState<string>();
    React.useEffect(() => setCopied(undefined), [addresses]);
    const copy = () => {
        if (!addresses) {
            return;
        }
        const { geojson, message } = build(addresses);
        navigator.clipboard
            .writeText(JSON.stringify(geojson))
            .then(() => setCopied(message))
            .catch((e: Error) => onError(e.message));
    };
    return (
        <>
            <WaButton
                size="s"
                appearance="outlined"
                title={title}
                disabled={addresses === undefined}
                onClick={copy}
            >
                {label}
            </WaButton>
            {copied && <p>{copied}</p>}
        </>
    );
};

export default CopyGeojsonButton;
