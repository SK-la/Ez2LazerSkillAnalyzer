// Copyright (c) ppy Pty Ltd <contact@ppy.sh>. Licensed under the MIT Licence.
// See the LICENSE file in the repository root for full licence text.

using System;

namespace osu.Framework.Localisation
{
    public readonly struct LocalisableString
    {
        public static implicit operator LocalisableString(string _) => throw new NotSupportedException();

        public static implicit operator LocalisableString(osu.Game.EzOsuGame.Localization.EzLocalizationManager.EzLocalisableString _) => throw new NotSupportedException();
    }
}

namespace osu.Game.EzOsuGame.Localization
{
    public static class EzLocalizationManager
    {
        public readonly record struct EzLocalisableString(string Chinese, string English);
    }
}
