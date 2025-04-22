export const formatTime = (seconds: number): string => {
    if (seconds < 0) {
        throw new Error('Seconds cannot be negative');
    } else if (seconds >= 86400) {
        throw new Error('Seconds cannot be greater than 86400 (> 1 day)');
    }

    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const remainingSeconds = Math.floor(seconds % 60);

    return [
        hours.toString().padStart(2, '0'),
        minutes.toString().padStart(2, '0'),
        remainingSeconds.toString().padStart(2, '0'),
    ].join(':');
};
