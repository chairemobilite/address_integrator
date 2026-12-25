import React from 'react';
import { Marker } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';

/** Address whose point can be moved by hand on its door (`deplacable`), see `MovableAddressMarker` */
export type MovableAddress = {
    /** `[longitude, latitude]` of the address on the map */
    coordinates: [number, number];
} & (
    | {
          source: 'rqa';
          identifiant_unique_adresse: string;
          /** Whether moving it also accepts it without property registry address: it has none */
          accept: boolean;
      }
    | {
          source: 'pr';
          id_provinc: string;
          /** Other units of its building with the same address, moved with it */
          id_provinc_meme_batiment: string[];
          numero: number;
          odonyme: string;
      }
);

/**
 * Marker of the open address of the address validation, dragged to move its point on its door: the point of a
 * RQA address without property registry address is saved with its decision (see `move_rqa_address` in the
 * api-server); the one of a property registry unit, and of the units of its building with the same address, is
 * corrected in the reference property registry, or saved apart on a copy of it (see `move_pr_address`). Must be a
 * child of the react-map-gl `Map`.
 * @param props.address Address to move
 * @param props.onMoved Called after the point is saved
 * @param props.onPressedChange Called with whether the marker is pressed, from the press to the release: while it is
 * dragged, and before
 * @param props.onError Called with the message of a failed request
 */
const MovableAddressMarker = ({
    address,
    onMoved,
    onPressedChange,
    onError,
}: {
    address: MovableAddress;
    onMoved: (address: MovableAddress) => void;
    onPressedChange: (pressed: boolean) => void;
    onError: (message: string) => void;
}): React.JSX.Element => {
    const { t } = useTranslation();
    // Incremented to put the marker back on the point of the address after a move fails
    const [reset, setReset] = React.useState(0);
    const move = (lon: number, lat: number) => {
        const moved =
            address.source === 'pr'
                ? request('addresses.movePr', {
                      id_provinc: address.id_provinc,
                      id_provinc_meme_batiment: address.id_provinc_meme_batiment,
                      numero: address.numero,
                      odonyme: address.odonyme,
                      lon,
                      lat,
                  })
                : request('addresses.move', {
                      identifiant_unique_adresse: address.identifiant_unique_adresse,
                      accept: address.accept,
                      lon,
                      lat,
                  });
        moved
            .then(() => onMoved(address))
            .catch((e: Error) => {
                setReset((count) => count + 1);
                onError(e.message);
            });
    };
    return (
        <Marker
            key={reset}
            longitude={address.coordinates[0]}
            latitude={address.coordinates[1]}
            draggable
            onDragEnd={({ lngLat }) => {
                onPressedChange(false);
                move(lngLat.lng, lngLat.lat);
            }}
        >
            <div
                className="movable-address"
                title={t('movableAddressMarker.title')}
                onPointerDown={() => onPressedChange(true)}
                onPointerUp={() => onPressedChange(false)}
            />
        </Marker>
    );
};

export default MovableAddressMarker;
