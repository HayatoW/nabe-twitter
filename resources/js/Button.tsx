import { cva, type VariantProps } from 'class-variance-authority';
import { clsx } from 'clsx';
import type { ComponentProps } from 'react';
import { twMerge } from 'tailwind-merge';

const buttonVariants = cva(
    'inline-flex shrink-0 items-center justify-center gap-2 rounded-full text-sm font-bold transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50',
    {
        variants: {
            variant: {
                default: 'bg-primary text-primary-foreground hover:bg-primary/90',
                outline: 'border border-border bg-background hover:bg-accent',
            },
            size: {
                default: 'h-10 px-5',
                sm: 'h-8 px-4',
            },
        },
        defaultVariants: { variant: 'default', size: 'default' },
    },
);

type ButtonProps = ComponentProps<'button'> & VariantProps<typeof buttonVariants>;

export function Button({ className, variant, size, ...props }: ButtonProps) {
    return <button data-slot="button" data-variant={variant} data-size={size}
        className={twMerge(clsx(buttonVariants({ variant, size }), className))} {...props} />;
}
