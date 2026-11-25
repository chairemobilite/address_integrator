/**
 * Ids of the streets selected with the selected street (shift-clicks on the map), to apply one action to all of
 * them, after a shift-click on the street `clickedId`: added, or removed when already in the group. The selected
 * street itself stays selected.
 * @param groupIds Ids of the streets of the group, without the selected street
 * @param selectedId Id of the selected street
 * @param clickedId Id of the street shift-clicked
 * @returns The ids of the streets of the group
 */
export const toggledGroupIds = (
    groupIds: number[],
    selectedId: number,
    clickedId: number
): number[] => {
    if (clickedId === selectedId) {
        return groupIds;
    }
    return groupIds.includes(clickedId)
        ? groupIds.filter((id) => id !== clickedId)
        : [...groupIds, clickedId];
};
