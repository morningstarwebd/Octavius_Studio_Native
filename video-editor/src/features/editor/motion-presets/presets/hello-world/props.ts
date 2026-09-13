import {helloWorldSchema, type HelloWorldProps} from './schema';

export const defaultHelloWorldProps: HelloWorldProps = helloWorldSchema.parse({});
