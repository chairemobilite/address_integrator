import React from 'react';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';

type Props = {
    summary: string;
    /** `[column, value]` pairs, in the table column order */
    attributes: [string, unknown][];
};

/** Collapsible table of the attributes of a database row, open by default */
const AttributesTable: React.FC<Props> = ({ summary, attributes }) => (
    <WaDetails summary={summary} open>
        <table className="attributes">
            <tbody>
                {attributes.map(([column, value]) => (
                    <tr key={column}>
                        <th>{column}</th>
                        <td>{value === null ? '' : String(value)}</td>
                    </tr>
                ))}
            </tbody>
        </table>
    </WaDetails>
);

export default AttributesTable;
