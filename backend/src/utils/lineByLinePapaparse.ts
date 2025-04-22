import fs from 'fs';
import Papa from 'papaparse';
import split2 from 'split2';

// Two-byte UTF characters (such as "ä") can break because the chunk might get
// split at the middle of the character, and papaparse parses the byte stream
// incorrectly. We can use `split2` to fix this, as it parses the
// chunks to lines correctly before passing the data to the stream.

export const readStreamStep = async function <T>(
    csvFilePath: string,
    callback: (i: number, obj: T) => Promise<void>
): Promise<void> {
    return new Promise<void>((resolve, reject) => {
        let header: string | undefined;
        let i = 0;

        const fileExists = fs.existsSync(csvFilePath);
        if (!fileExists) {
            reject(new Error(`File not found: ${csvFilePath}`));
            return;
        }

        const fileStream = fs.createReadStream(csvFilePath).pipe(split2());

        fileStream
            .on('data', async (line: string) => {
                fileStream.pause();
                if (!header) {
                    header = line.toString();
                } else {
                    const csvString = header + '\n' + line.toString();
                    const obj = Papa.parse(csvString, {
                        header: true,
                        dynamicTyping: true,
                        quoteChar: '"',
                        delimiter: ',',
                    }).data[0];
                    await callback(i, obj as T);
                }
                i++;
                fileStream.resume();
            })
            .on('end', function () {
                resolve();
            })
            .on('error', (error: Error) => {
                /* eslint-disable no-console */
                console.error(error);
                /* eslint-enable no-console */
                reject(error);
            });
    });
};
