import { usePage } from '@inertiajs/react';
import { Avatar, AvatarFallback, AvatarImage } from '@ui-sdk/react/avatar';
import type { SharedProps } from './page-props';

export default function OwnerAvatar({ className }: { className: string }) {
    const { name, avatar } = usePage<SharedProps>().props.ownerIdentity;
    return (
        <Avatar className={className} aria-hidden="true">
            {avatar && <AvatarImage src={avatar} alt="" />}
            <AvatarFallback>{Array.from(name)[0]}</AvatarFallback>
        </Avatar>
    );
}
