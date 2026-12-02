import React from 'react';

import { request } from '../socket.js';
import AttributesTable from './AttributesTable.js';
import ParsedStreetsTable, { type ParsedStreet } from './ParsedStreetsTable.js';
import type { StreetNameLocation } from './StreetSearch.js';

/** Road segment as returned by `rqrr.roadSegment` */
type RoadSegment = {
    /** `[column, value]` pairs in the RQRR table column order */
    attributes: [string, unknown][];
    /** Distinct left and right street names */
    streets: {
        side: 'gauche' | 'droite';
        municipality_code: number;
        street: ParsedStreet;
        /** Other street names of the municipality only differing by their discriminator */
        other_discriminators: { location: StreetNameLocation; street: ParsedStreet }[];
        /** Whether the name names a place (island, lake...) on a virtual segment, not a street */
        is_place: boolean;
    }[];
};

type Props = {
    /** Id of the road segment in the RQRR table */
    segmentId: number;
    /** Called with a street name only differing by its discriminator, when its button is clicked */
    onStreetSelect: (street: StreetNameLocation) => void;
    onError: (message: string) => void;
};

/** Colored street names, always visible, above a collapsible table of all the attributes of an RQRR road segment */
const RoadSegmentAttributes: React.FC<Props> = ({ segmentId, onStreetSelect, onError }) => {
    const [segment, setSegment] = React.useState<RoadSegment>();

    React.useEffect(() => {
        // Ignore responses of segments replaced by a newer one
        let current = true;
        setSegment(undefined);
        request<RoadSegment | null>('rqrr.roadSegment', segmentId)
            .then((found) => current && setSegment(found ?? undefined))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [segmentId, onError]);

    return (
        <>
            {segment?.streets.map(
                ({ side, municipality_code, street, other_discriminators, is_place }) => {
                    // The side and municipality distinguish the sides when they have different street names
                    const twoSides = segment.streets.length > 1;
                    const municipalityCode = twoSides ? municipality_code : undefined;
                    return (
                        <React.Fragment key={`${street.original} ${municipality_code}`}>
                            {is_place && (
                                <p>
                                    <small>
                                        Segment virtuel du RQRR : « {street.original} » est un lieu
                                        (île, lac…), pas une rue. Les lieux OSM ne sont téléchargés
                                        que par le bouton OSM des limites de la carte : le cliquer
                                        pour vérifier que ce lieu est dans OSM.
                                    </small>
                                </p>
                            )}
                            <ParsedStreetsTable
                                streets={[street]}
                                caption={
                                    twoSides
                                        ? `Côté ${side} (dans le sens de numérisation)`
                                        : undefined
                                }
                                municipalityCode={municipalityCode}
                            />
                            {other_discriminators.length > 0 && (
                                <ParsedStreetsTable
                                    streets={other_discriminators.map((other) => other.street)}
                                    caption="Même nom, autre discriminant ou aucun"
                                    municipalityCode={municipalityCode}
                                    onSelect={(index) =>
                                        onStreetSelect(other_discriminators[index].location)
                                    }
                                />
                            )}
                        </React.Fragment>
                    );
                }
            )}
            <AttributesTable
                summary="Attributs du segment RQRR"
                attributes={segment?.attributes ?? []}
            />
        </>
    );
};

export default RoadSegmentAttributes;
