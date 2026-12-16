' With numa faixa: valor, negrito e cor de fundo; RGB.
'@espera A1 = 5
'@espera B2 = 5
'@espera C1 = TRUE
'@espera C2 = 255
'@espera C3 = 16711680
'@espera C4 = FALSE
Sub Teste()
    With Range("A1:B2")
        .Value = 5
        .Font.Bold = True
        .Interior.Color = RGB(255, 0, 0)
    End With
    Range("C1").Value = Range("A1").Font.Bold
    Range("C2").Value = Range("B2").Interior.Color
    Range("C3").Value = RGB(0, 0, 255)
    Range("C4").Value = Range("C3").Font.Bold
End Sub
