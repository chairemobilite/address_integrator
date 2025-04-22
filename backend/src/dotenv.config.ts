import env from '../../.env.json' with { type: 'json' };

// For some reason, dotenv does not work with NOdeNext, becuase each time a ts file in s nested directory imports dotenv, the path to the .env changes and is not the root file.
for (const key in env) {
    process.env[key] = (env as { [key: string]: string | number })[key].toString();
}
