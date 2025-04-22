import { describe, test, expect } from 'vitest';
import { formatTime } from '../TimeUtils.js';

describe('TimeUtils', () => {
    describe('formatTime', () => {
        test('formats 0 seconds correctly', () => {
            expect(formatTime(0)).toBe('00:00:00');
        });

        test('formats seconds only correctly', () => {
            expect(formatTime(45)).toBe('00:00:45');
        });

        test('formats minutes and seconds correctly', () => {
            expect(formatTime(125)).toBe('00:02:05');
        });

        test('formats hours, minutes, and seconds correctly', () => {
            expect(formatTime(3725)).toBe('01:02:05');
        });

        test('formats large numbers correctly', () => {
            expect(formatTime(36000)).toBe('10:00:00');
        });

        test('handles decimal numbers by flooring them', () => {
            expect(formatTime(61.7)).toBe('00:01:01');
        });

        test('handles multiple hours correctly', () => {
            expect(formatTime(7384)).toBe('02:03:04');
        });

        test('handles negative seconds', () => {
            expect(() => formatTime(-1)).toThrow('Seconds cannot be negative');
        });

        test('handles seconds greater than 1 day', () => {
            expect(() => formatTime(86401)).toThrow(
                'Seconds cannot be greater than 86400 (> 1 day)'
            );
        });

        test('handles seconds equal to 1 day', () => {
            expect(() => formatTime(86400)).toThrow(
                'Seconds cannot be greater than 86400 (> 1 day)'
            );
        });
    });
});
