import React from 'react';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';

import { request } from '../socket.js';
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
            {segment?.streets.map(({ side, municipality_code, street, other_discriminators }) => {
                // The side and municipality distinguish the sides when they have different street names
                const twoSides = segment.streets.length > 1;
                const municipalityCode = twoSides ? municipality_code : undefined;
                return (
                    <React.Fragment key={`${street.original} ${municipality_code}`}>
                        <ParsedStreetsTable
                            streets={[street]}
                            caption={
                                twoSides ? `Côté ${side} (dans le sens de numérisation)` : undefined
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
            })}
            <WaDetails summary="Attributs du segment RQRR" open>
                <table className="attributes">
                    <tbody>
                        {segment?.attributes.map(([column, value]) => (
                            <tr key={column}>
                                <th>{column}</th>
                                <td>{value === null ? '' : String(value)}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </WaDetails>
        </>
    );
};

export default RoadSegmentAttributes;
