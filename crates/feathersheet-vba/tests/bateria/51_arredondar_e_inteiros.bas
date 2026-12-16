' Round e CInt do VBA arredondam para o par (2,5 → 2); a função da planilha, para longe do zero.
'@espera A1 = 2
'@espera A2 = 4
'@espera A3 = -3
'@espera A4 = -2
'@espera A5 = 2
'@espera A6 = 4
'@espera A7 = 3
'@espera A8 = -1
'@espera A9 = 3
'@espera A10 = 2
Sub Teste()
    Range("A1").Value = Round(2.5)
    Range("A2").Value = Round(3.5)
    Range("A3").Value = Int(-2.5)
    Range("A4").Value = Fix(-2.5)
    Range("A5").Value = CInt(2.5)
    Range("A6").Value = CInt(3.5)
    Range("A7").Value = 7 \ 2
    Range("A8").Value = -7 Mod 3
    Range("A9").Value = Application.WorksheetFunction.Round(2.5, 0)
    Range("A10").Value = CLng(1.5) + CLng(0.5)
End Sub
