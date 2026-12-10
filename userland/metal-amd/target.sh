# SPDX-License-Identifier: MIT
# Sourced by the Radeon Mesa and AIR builds after they set ROOT.
case "${ONEIOS_RADEON_BUILD:-20F66}" in
    20F66)
        TARGET_ID='iPhone10,3 20F66'
        IOS_TBD=${IOS_TBD:-$ROOT/out/ios16-tbd}
        IOS_MIN=16.5
        IOS_TARGET=arm64-apple-ios16.5
        ;;
    24B156)
        TARGET_ID='iPhone18,2 24B156'
        IOS_MIN=27.0
        IOS_TARGET=arm64e-apple-ios27.0
        if [ -z "${IOS_TBD:-}" ]; then
            echo 'metal-amd: set IOS_TBD to stubs generated from the 24B156 shared cache' >&2
            return 1
        fi
        ;;
    *)
        echo "metal-amd: unknown firmware build $ONEIOS_RADEON_BUILD" >&2
        return 1
        ;;
esac
IOS_ARCH=${IOS_TARGET%%-*}
export IOS_TBD IOS_MIN IOS_TARGET
