import React, { JSX } from 'react';
import type { FeatureCollection } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { osmNodesToAdd } from './osmNodesToAdd.js';

/**
 * Button copying in the clipboard the combined addresses of the map view to add in OSM as nodes (see
 * `osmNodesToAdd`), as a GeoJSON FeatureCollection of points with their OSM tags, to paste in iD (the fork of
 * the Chaire Mobilité creates a node per point at its position); the numbers of copied and left out addresses are
 * shown after the copy
 * @param props.addresses Addresses of the map view of the municipality, none below the minimum zoom
 * @param props.onError Called with the message of a failed copy
 */
const CopyOsmNodesButton = ({
    addresses,
    onError,
}: {
    addresses?: FeatureCollection;
    onError: (message: string) => void;
}): JSX.Element => {
    const [copied, setCopied] = React.useState<string>();
    React.useEffect(() => setCopied(undefined), [addresses]);
    const copy = () => {
        const { nodes, skipped } = osmNodesToAdd(addresses);
        navigator.clipboard
            .writeText(JSON.stringify(nodes))
            .then(() =>
                setCopied(
                    `${nodes.features.length} adresses copiées ; sans code postal : ${skipped.sans_code_postal}, ` +
                        `plusieurs codes postaux : ${skipped.plusieurs_codes_postaux}, ` +
                        `sur plusieurs points : ${skipped.plusieurs_points}`
                )
            )
            .catch((e: Error) => onError(e.message));
    };
    return (
        <>
            <WaButton
                size="s"
                appearance="outlined"
                title="Adresses absentes d'OSM sans entrée OSM proche, à coller comme nœuds dans iD"
                disabled={addresses === undefined}
                onClick={copy}
            >
                Copier les adresses à ajouter dans OSM
            </WaButton>
            {copied && <p>{copied}</p>}
        </>
    );
};

export default CopyOsmNodesButton;
