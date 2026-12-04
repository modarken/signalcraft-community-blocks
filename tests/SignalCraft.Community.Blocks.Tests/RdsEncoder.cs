namespace Community.Tests;

/// <summary>
/// Writes an FM multiplex carrying RDS, so the decoder can be proved without
/// a transmitter. The pattern is PetRadio's RDS self-test: encode, feed it
/// back, and check what comes out.
/// </summary>
/// <remarks>
/// <para>
/// It is a real test rather than a tautology because the encoder is written
/// from the standard (IEC 62106 / NRSC-4), not from the decoder: the checkword
/// is computed here by its own polynomial division and offset words written
/// out again, so a wrong generator or offset on either side leaves the
/// decoder's synchroniser with nothing to lock to.
/// </para>
/// <para>
/// The signal: a 1 kHz tone standing in for programme audio, the 19 kHz
/// pilot, and the RDS subcarrier at 57 kHz - the group bits differentially
/// encoded, biphase coded at 1187.5 symbols a second and double-sideband
/// modulated onto the subcarrier. The biphase symbols are rectangular, which
/// is what the block's matched filter is matched to; a real station shapes
/// them, which changes the spectrum and not the decision.
/// </para>
/// </remarks>
internal sealed class RdsEncoder
{
    private const uint Generator = 0x5B9; // x^10 + x^8 + x^7 + x^5 + x^4 + x^3 + 1
    private const uint OffsetA = 0x0FC;
    private const uint OffsetB = 0x198;
    private const uint OffsetC = 0x168;
    private const uint OffsetD = 0x1B4;

    public ushort Pi { get; init; } = 0x3B2A;
    public int Pty { get; init; } = 5;                       // RBDS "Rock"
    public string Ps { get; init; } = "KYOT-FM ";            // exactly 8
    public string RadioText { get; init; } = "Now Playing: Bill Evans - Peace Piece";
    public int RadioTextFlag { get; init; }

    /// <summary>The bits of one round of groups: the four 0A groups of the
    /// station name, then the 2A groups of the radio text.</summary>
    public List<bool> Bits()
    {
        var bits = new List<bool>();
        for (int segment = 0; segment < 4; segment++)
        {
            ushort b = (ushort)((0 << 12) | (Pty << 5) | segment);
            ushort d = (ushort)((Ps[segment * 2] << 8) | Ps[(segment * 2) + 1]);
            Group(bits, Pi, b, 0xE0CD, d);
        }

        // The text, ended by a carriage return when shorter than 64, padded to
        // a whole number of 4-character segments.
        string text = RadioText.Length < 64 ? RadioText + "\r" : RadioText;
        text = text.PadRight((text.Length + 3) / 4 * 4);
        for (int segment = 0; segment < text.Length / 4; segment++)
        {
            ushort b = (ushort)((2 << 12) | (Pty << 5) | (RadioTextFlag << 4) | segment);
            ushort c = (ushort)((text[segment * 4] << 8) | text[(segment * 4) + 1]);
            ushort d = (ushort)((text[(segment * 4) + 2] << 8) | text[(segment * 4) + 3]);
            Group(bits, Pi, b, c, d);
        }

        return bits;
    }

    /// <summary>
    /// <paramref name="seconds"/> of multiplex at <paramref name="mpxRate"/>,
    /// the rounds of groups repeated for as long as it lasts.
    /// </summary>
    public float[] Multiplex(double mpxRate, double seconds, double rdsLevel = 0.05, int noiseSeed = 0, double noise = 0)
    {
        List<bool> round = Bits();
        int n = (int)(mpxRate * seconds);
        var mpx = new float[n];
        var random = new Random(noiseSeed);

        const double SymbolRate = 1187.5;
        int symbol = -1;
        bool level = false; // the differentially encoded bit being sent

        for (int i = 0; i < n; i++)
        {
            double t = i / mpxRate;
            double symbols = t * SymbolRate;
            int k = (int)symbols;
            if (k != symbol)
            {
                symbol = k;
                level ^= round[k % round.Count];
            }

            // Biphase: the first half of the symbol carries the bit, the
            // second half its inverse.
            bool firstHalf = symbols - k < 0.5;
            double biphase = (level ? 1d : -1d) * (firstHalf ? 1d : -1d);

            double sample =
                (0.1 * Math.Sin(2 * Math.PI * 1_000 * t))
                + (0.09 * Math.Sin(2 * Math.PI * 19_000 * t))
                + (rdsLevel * biphase * Math.Cos(2 * Math.PI * 57_000 * t));
            if (noise > 0) sample += noise * ((random.NextDouble() * 2) - 1);
            mpx[i] = (float)sample;
        }

        return mpx;
    }

    private static void Group(List<bool> bits, ushort a, ushort b, ushort c, ushort d)
    {
        Block(bits, a, OffsetA);
        Block(bits, b, OffsetB);
        Block(bits, c, OffsetC);
        Block(bits, d, OffsetD);
    }

    /// <summary>16 information bits then their 10-bit checkword, most
    /// significant bit first.</summary>
    private static void Block(List<bool> bits, ushort info, uint offset)
    {
        uint word = ((uint)info << 10) | (Checkword(info) ^ offset);
        for (int i = 25; i >= 0; i--) bits.Add(((word >> i) & 1) != 0);
    }

    /// <summary>The remainder of info * x^10 divided by the generator.</summary>
    private static uint Checkword(ushort info)
    {
        uint register = (uint)info << 10;
        for (int bit = 25; bit >= 10; bit--)
        {
            if ((register & (1u << bit)) != 0) register ^= Generator << (bit - 10);
        }
        return register & 0x3FF;
    }
}
