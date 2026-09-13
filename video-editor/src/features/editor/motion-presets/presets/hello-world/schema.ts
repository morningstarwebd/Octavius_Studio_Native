import {z} from 'zod';

export const helloWorldSchema = z.object({
  title: z.string().default('Motion Graphics Studio'),
});

export type HelloWorldProps = z.infer<typeof helloWorldSchema>;
